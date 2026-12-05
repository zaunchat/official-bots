//! Reminders: `/remind when text` pings you in the same channel later. `/reminders` lists yours
//! and lets you cancel one. Reminders are kept in the bot's storage and re-armed whenever the bot
//! starts, so they survive restarts and updates; one that came due while the bot was stopped is
//! sent as soon as it is back.

pub mod when;

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use zaun_bot::prelude::*;
use zaun_bot::types::OptionKind;
use zaun_bot::{messages, storage, timers};

/// The most reminders one member may have waiting.
const PER_MEMBER: usize = 25;
/// The most reminders the bot keeps in one community.
const TOTAL: usize = 5000;
/// Storage key prefix.
const PREFIX: &str = "r:";

/// A reminder as stored under `r:<id>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Reminder {
    member: String,
    channel: String,
    text: String,
    /// When it is due, Unix seconds.
    due: u64,
}

#[derive(Default)]
struct Reminders {
    /// Storage key -> armed timer id.
    armed: HashMap<String, u64>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn all_keys() -> Vec<String> {
    let mut keys = Vec::new();
    let mut after: Option<String> = None;
    while let Ok(page) = storage::list_keys(PREFIX, after.as_deref(), 500) {
        let done = page.len() < 500;
        after = page.last().cloned();
        keys.extend(page);
        if done || keys.len() >= TOTAL * 2 {
            break;
        }
    }
    keys
}

fn load(key: &str) -> Option<Reminder> {
    let bytes = storage::get(key).ok()??;
    serde_json::from_slice(&bytes).ok()
}

fn mine(member: &str) -> Vec<(String, Reminder)> {
    let mut list: Vec<(String, Reminder)> = all_keys()
        .into_iter()
        .filter_map(|k| load(&k).map(|r| (k, r)))
        .filter(|(_, r)| r.member == member)
        .collect();
    list.sort_by_key(|(_, r)| r.due);
    list
}

/// Shortens text for a list or a select option.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        format!("{}…", text.chars().take(max - 1).collect::<String>())
    }
}

fn list_reply(member: &str) -> Reply {
    let list = mine(member);
    if list.is_empty() {
        return Reply::new()
            .content("You have no reminders waiting. Set one with /remind.")
            .ephemeral();
    }
    let t = now();
    let lines: Vec<String> = list
        .iter()
        .map(|(_, r)| {
            format!(
                "• {}: {}",
                when::say(r.due.saturating_sub(t)),
                clip(&r.text, 80)
            )
        })
        .collect();
    let options: Vec<(String, String)> = list
        .iter()
        .take(25)
        .map(|(k, r)| {
            (
                clip(
                    &format!("{}: {}", when::say(r.due.saturating_sub(t)), r.text),
                    100,
                ),
                k.clone(),
            )
        })
        .collect();
    let refs: Vec<(&str, &str)> = options
        .iter()
        .map(|(l, v)| (l.as_str(), v.as_str()))
        .collect();
    Reply::new()
        .content(format!("Your reminders:\n{}", lines.join("\n")))
        .row(ActionRow::select(
            Select::strings("cancel", &refs).placeholder("Cancel a reminder…"),
        ))
        .ephemeral()
}

impl Reminders {
    fn arm(&mut self, key: &str, due: u64) {
        if let Some(old) = self.armed.remove(key) {
            timers::cancel(old);
        }
        // Overdue (the bot was stopped when it came due): send it in a second.
        let ms = due.saturating_sub(now()).max(1).saturating_mul(1000);
        match timers::after(ms, key) {
            Ok(id) => {
                self.armed.insert(key.to_owned(), id);
            }
            Err(e) => log_info!("reminder {key} not armed: {}", e.code),
        }
    }

    fn rearm_all(&mut self) {
        for key in all_keys() {
            if let Some(r) = load(&key) {
                self.arm(&key, r.due);
            }
        }
    }

    fn cancel(&mut self, key: &str) {
        if let Some(id) = self.armed.remove(key) {
            timers::cancel(id);
        }
        let _ = storage::delete(key);
    }
}

impl Bot for Reminders {
    fn on_start(&mut self, _: &Config) {
        self.rearm_all();
    }

    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        vec![
            SlashCommand::new("remind", "Remind you of something later, in this channel")
                .option(
                    CommandOptionBuilder::new(
                        OptionKind::String,
                        "when",
                        "How long from now, like 10m, 2h, 1d or 1h 30m",
                    )
                    .required()
                    .length(1, 40),
                )
                .option(
                    CommandOptionBuilder::new(OptionKind::String, "text", "What to remind you of")
                        .required()
                        .length(1, 1000),
                )
                .build(),
            SlashCommand::new("reminders", "See your reminders and cancel one").build(),
        ]
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        match command.name.as_str() {
            "remind" => {
                let secs = match when::parse(command.str("when").unwrap_or("")) {
                    Ok(s) => s,
                    Err(why) => {
                        let _ = ctx.reply_ephemeral(format!("I can't set that reminder: {why}."));
                        return;
                    }
                };
                let text = command.str("text").unwrap_or("").trim().to_owned();
                if text.is_empty() {
                    let _ = ctx.reply_ephemeral("Tell me what to remind you of.");
                    return;
                }
                let member = ctx.member.member_id.clone();
                let keys = all_keys();
                if keys.len() >= TOTAL {
                    let _ = ctx.reply_ephemeral(
                        "This community has too many reminders waiting. Try again later.",
                    );
                    return;
                }
                if mine(&member).len() >= PER_MEMBER {
                    let _ = ctx.reply_ephemeral(format!("You already have {PER_MEMBER} reminders waiting. Cancel one with /reminders first."));
                    return;
                }
                let reminder = Reminder {
                    member,
                    channel: ctx.channel_id.clone(),
                    text,
                    due: now() + secs,
                };
                let key = format!("{PREFIX}{}", ctx.id);
                let saved = serde_json::to_vec(&reminder)
                    .map_err(|e| e.to_string())
                    .and_then(|b| storage::set(&key, &b).map_err(|e| e.code));
                if let Err(code) = saved {
                    log_info!("reminder not saved: {code}");
                    let _ = ctx.reply_ephemeral("I can't save reminders right now (my storage is full or not granted). Ask the community owner.");
                    return;
                }
                self.arm(&key, reminder.due);
                let _ = ctx.reply_ephemeral(format!(
                    "⏰ Got it. I'll remind you here {}.",
                    when::say(secs)
                ));
            }
            "reminders" => {
                let _ = ctx.reply(list_reply(&ctx.member.member_id));
            }
            _ => {}
        }
    }

    fn on_component(&mut self, ctx: Context, component: ComponentData) {
        if component.custom_id != "cancel" {
            return;
        }
        for key in &component.values {
            // Only a reminder of the member who clicked can be cancelled.
            if key.starts_with(PREFIX)
                && load(key).is_some_and(|r| r.member == ctx.member.member_id)
            {
                self.cancel(key);
            }
        }
        let _ = ctx.update_message(list_reply(&ctx.member.member_id));
    }

    fn on_timer(&mut self, _id: u64, tag: String) {
        self.armed.remove(&tag);
        let Some(r) = load(&tag) else {
            return;
        };
        let late = now().saturating_sub(r.due);
        let note = if late > 120 {
            " (late: I was offline when it was due)"
        } else {
            ""
        };
        let body = Reply::new()
            .content(format!(
                "⏰ {}, you asked me to remind you{note}:\n> {}",
                mention::member(&r.member),
                r.text
            ))
            .mention_member(r.member.clone())
            .build();
        if let Err(e) = messages::send(&r.channel, &body, None) {
            log_info!("reminder {tag} not sent to its channel: {}", e.code);
        }
        let _ = storage::delete(&tag);
    }
}

export_bot!(Reminders);
