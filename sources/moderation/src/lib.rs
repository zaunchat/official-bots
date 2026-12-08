//! Moderation: warnings that are kept (`/warn`, `/warnings`, `/clearwarns`), with optional
//! escalation to a timeout; `/timeout`, `/untimeout`, `/kick`, `/ban` and `/unban` with
//! reasons; `/purge` (up to 100 messages); and a mod-log channel that records the bot's actions
//! and what happens around them: bans and unbans, timeouts, edits with the text before them,
//! and deletions.
//!
//! It complements the host's own AutoMod (filters and limits) and never filters messages
//! itself. Each command is offered only to members who hold the matching permission; the bot
//! also checks rank the way the host does, because the host checks the bot's rank, not the
//! moderator's. The owner sets it up with the owner-only `/mod-settings`.

pub mod duration;
pub mod rank;
pub mod settings;

use std::collections::{HashMap, VecDeque};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use zaun_bot::prelude::*;
use zaun_bot::types::{MemberBan, MemberTimeout, MemberUnban, OptionKind, OptionValue};
use zaun_bot::{community, messages, moderation, storage};

use settings::{Settings, Warnings};

const KICK_MEMBERS: u64 = 1 << 7;
const BAN_MEMBERS: u64 = 1 << 8;
const TIMEOUT_MEMBERS: u64 = 1 << 9;
const MANAGE_MESSAGES: u64 = 1 << 18;
/// `default_member_permissions(0)`: the owner only.
const OWNER_ONLY: u64 = 0;

const SETTINGS_KEY: &str = "settings";
const BANS_KEY: &str = "bans";
const EDIT_RING_KEY: &str = "edit-ring";
/// Logged edits whose text the bot can still take back when the message is deleted. Past
/// this, the oldest entries lose their text at once.
const EDITS_KEPT: usize = 2000;
const BANS_KEPT: usize = 200;
/// Messages whose author the bot remembers (in memory only), to say who wrote a deleted one.
const AUTHORS_KEPT: usize = 5000;
/// How long the bot's own actions keep it from logging the host's event about them.
const OWN_ACTION_MS: u64 = 15_000;
/// How much history `/purge` reads: five pages of 100.
const PURGE_PAGES: usize = 5;
/// How much of a message's text an edit entry quotes.
const QUOTE_MAX: usize = 1500;

const RED: u32 = 0x00e0_3131;
const ORANGE: u32 = 0x00f0_8c00;
const YELLOW: u32 = 0x00f5_9f00;
const GREEN: u32 = 0x002f_9e44;
const BLUE: u32 = 0x0019_71c2;
const VIOLET: u32 = 0x0070_48e8;
const GRAY: u32 = 0x0086_8e96;

/// A ban, kept for `/unban`'s suggestions.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct BanRecord {
    member: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    at: u64,
    /// Banned through this bot: the host never lets a bot lift its own bans.
    #[serde(default)]
    by_me: bool,
}

/// A mod-log entry that quotes an edited message: what to take back if it is deleted.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct EditEntry {
    log_channel: String,
    log_message: String,
    author: String,
    channel: String,
}

#[derive(Default)]
struct Moderation {
    settings: Settings,
    /// The bot's own member id.
    me: Option<String>,
    /// message id -> (author, channel), newest last; memory only.
    authors: HashMap<String, (String, String)>,
    author_order: VecDeque<String>,
    /// Members the bot just timed out, and channels it just purged (ms), so the host's events
    /// about them are not logged twice.
    timed_out: HashMap<String, u64>,
    purged: HashMap<String, u64>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    storage::get(key)
        .ok()
        .flatten()
        .and_then(|b| serde_json::from_slice(&b).ok())
}

fn store<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    storage::set(key, &bytes).map_err(|e| e.code)
}

fn warns_key(member: &str) -> String {
    format!("warns:{member}")
}

fn edit_key(message: &str) -> String {
    format!("edit:{message}")
}

/// `text` cut to `max` characters, with an ellipsis when cut.
fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut s: String = text.chars().take(max.saturating_sub(1)).collect();
    s.push('…');
    s
}

/// `text` as a Markdown quote.
fn quote(text: &str) -> String {
    let text = cut(text, QUOTE_MAX);
    if text.trim().is_empty() {
        return "> *(no text)*".to_owned();
    }
    text.lines()
        .map(|l| format!("> {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The role positions of the community, by role id.
fn positions() -> HashMap<String, u32> {
    community::list_roles()
        .map(|roles| roles.into_iter().map(|r| (r.role_id, r.position)).collect())
        .unwrap_or_default()
}

/// A mod-log entry.
fn entry(title: &str, color: u32, lines: &[(&str, String)]) -> EmbedBuilder {
    let text = lines
        .iter()
        .map(|(k, v)| format!("**{k}:** {v}"))
        .collect::<Vec<_>>()
        .join("\n");
    EmbedBuilder::new()
        .title(title)
        .color(color)
        .description(text)
        .timestamp(now())
}

/// The reason line of an entry.
fn reason_line(reason: Option<&str>) -> String {
    reason.map_or("*(none given)*".to_owned(), |r| cut(r, 1000))
}

/// What a moderator is told when the host refuses an action.
fn refused(what: &str, e: &HostError, permission: &str) -> String {
    match e.code.as_str() {
        "FORBIDDEN" => format!(
            "I couldn't {what}: the host refused. My highest role must be above theirs, and I \
             need the {permission} permission."
        ),
        "NOT_GRANTED" => {
            format!("I couldn't {what}: the owner hasn't granted me what it needs ({permission}).")
        }
        "CONFLICT" => format!("I couldn't {what}: it is already done, or not possible now."),
        "NOT_FOUND" => format!("I couldn't {what}: I can't find them."),
        code => format!("I couldn't {what} ({code})."),
    }
}

/// The edit entry with its text taken back, once the message is deleted.
fn redacted(e: &EditEntry) -> Reply {
    Reply::new().embed(entry(
        "Message edited",
        BLUE,
        &[
            ("Member", mention::member(&e.author)),
            ("Channel", format!("<#{}>", e.channel)),
            ("Text", "*(removed: the message was deleted)*".to_owned()),
        ],
    ))
}

/// The answer to `/mod-settings show`.
fn describe(s: &Settings) -> String {
    let on = |b: bool| if b { "on" } else { "off" };
    let escalation = if s.escalate_at == 0 {
        "off".to_owned()
    } else {
        format!(
            "every {} warnings, a timeout of {}",
            s.escalate_at,
            duration::say(s.escalate_secs)
        )
    };
    format!(
        "**Mod log:** {}\n**Escalation:** {escalation}\n**Tell members by direct message:** {}\n\
         **Log edits:** {}\n**Log deletions:** {}",
        s.log_label(),
        on(s.notify),
        on(s.log_edits),
        on(s.log_deletes),
    )
}

impl Moderation {
    /// Posts an entry in the mod log, if there is one. Returns where it went.
    fn log(&self, embed: EmbedBuilder) -> Option<(String, String)> {
        let channel = self.settings.log_channel.clone()?;
        match messages::send(&channel, &Reply::new().embed(embed).silent().build(), None) {
            Ok(id) => Some((channel, id)),
            Err(e) => {
                log_info!("mod log not written: {}", e.code);
                None
            }
        }
    }

    /// Tells a member by direct message, when the owner turned that on. Whether it arrived.
    fn notify(&self, member: &str, text: String) -> bool {
        if !self.settings.notify {
            return false;
        }
        match messages::dm(member, &Reply::new().content(text).build()) {
            Ok(_) => true,
            Err(e) => {
                log_info!("no direct message to {member}: {}", e.code);
                false
            }
        }
    }

    /// The member named by option `name`: the command's resolved copy, or the host's.
    fn target(command: &CommandData, name: &str) -> Option<Member> {
        let Some(OptionValue::Id(id)) = command.value(name) else {
            return None;
        };
        command
            .resolved
            .members
            .iter()
            .find(|m| &m.member_id == id)
            .cloned()
            .or_else(|| community::get_member(id).ok())
    }

    /// Whether the invoker may act on `target`; tells them why not.
    fn may_act(&self, ctx: &Context, target: &Member) -> bool {
        let check = rank::check(
            (&ctx.member.member_id, &ctx.member.role_ids),
            (&target.member_id, &target.role_ids),
            self.settings.owner.as_deref(),
            self.me.as_deref(),
            &positions(),
        );
        match check {
            Ok(()) => true,
            Err(why) => {
                let _ = ctx.reply_ephemeral(why.say(self.settings.owner.is_some()));
                false
            }
        }
    }

    fn remember_author(&mut self, message: &Message) {
        if self.authors.len() >= AUTHORS_KEPT
            && let Some(old) = self.author_order.pop_front()
        {
            self.authors.remove(&old);
        }
        self.authors.insert(
            message.message_id.clone(),
            (message.author_id.clone(), message.channel_id.clone()),
        );
        self.author_order.push_back(message.message_id.clone());
    }

    // ---- warnings ------------------------------------------------------------------

    fn warn(&mut self, ctx: &Context, command: &CommandData) {
        let Some(target) = Self::target(command, "member") else {
            let _ = ctx.reply_ephemeral("Pick a member.");
            return;
        };
        if !self.may_act(ctx, &target) {
            return;
        }
        let reason = match settings::check_reason(command.str("reason")) {
            Ok(Some(r)) => r,
            Ok(None) => {
                let _ = ctx.reply_ephemeral("Say why: the reason is kept with the warning.");
                return;
            }
            Err(why) => {
                let _ = ctx.reply_ephemeral(format!("I can't use that reason: {why}."));
                return;
            }
        };
        let key = warns_key(&target.member_id);
        let mut warns: Warnings = load(&key).unwrap_or_default();
        let number = warns.add(&reason, &ctx.member.member_id, now());
        if let Err(code) = store(&key, &warns) {
            log_info!("warning not saved: {code}");
            let _ = ctx.reply_ephemeral(
                "I couldn't save the warning (my storage is full or not granted).",
            );
            return;
        }
        let count = warns.list.len();
        let told = self.notify(
            &target.member_id,
            format!("You got a warning from the moderators: {reason}"),
        );
        self.log(entry(
            "Warned",
            YELLOW,
            &[
                ("Member", mention::member(&target.member_id)),
                ("Moderator", mention::member(&ctx.member.member_id)),
                ("Reason", reason_line(Some(&reason))),
                ("Warnings", count.to_string()),
            ],
        ));
        let mut answer = format!(
            "Warned {} (warning #{number}; {count} in all).",
            target.display_name
        );
        if self.settings.notify && !told {
            answer.push_str(" I couldn't tell them by direct message (they may have turned off messages from bots).");
        }
        if settings::escalates(count, self.settings.escalate_at) {
            answer.push(' ');
            answer.push_str(&self.escalate(&target, count));
        }
        let _ = ctx.reply_ephemeral(answer);
    }

    /// Times a member out for reaching `count` warnings. Says what happened.
    fn escalate(&mut self, target: &Member, count: usize) -> String {
        let secs = self.settings.escalate_secs;
        let until = now() + secs * 1000;
        let reason = format!("{count} warnings");
        match community::timeout(&target.member_id, Some(until), Some(&reason)) {
            Ok(()) => {
                self.timed_out.insert(target.member_id.clone(), now());
                self.notify(
                    &target.member_id,
                    format!(
                        "You are timed out for {} after {count} warnings.",
                        duration::say(secs)
                    ),
                );
                self.log(entry(
                    &format!("Timed out for {}", duration::say(secs)),
                    ORANGE,
                    &[
                        ("Member", mention::member(&target.member_id)),
                        ("Moderator", "me, for the warnings".to_owned()),
                        ("Reason", reason),
                    ],
                ));
                format!(
                    "That is {count} warnings: they are timed out for {}.",
                    duration::say(secs)
                )
            }
            Err(e) => refused("time them out for the warnings", &e, "Timeout members"),
        }
    }

    fn warnings(ctx: &Context, command: &CommandData) {
        let Some(target) = Self::target(command, "member") else {
            let _ = ctx.reply_ephemeral("Pick a member.");
            return;
        };
        let warns: Warnings = load(&warns_key(&target.member_id)).unwrap_or_default();
        if warns.list.is_empty() {
            let _ = ctx.reply_ephemeral(format!("{} has no warnings.", target.display_name));
            return;
        }
        let at = now();
        let mut text = format!(
            "**{} warning{}** for {}:\n",
            warns.list.len(),
            if warns.list.len() == 1 { "" } else { "s" },
            mention::member(&target.member_id)
        );
        let shown = warns.list.iter().rev().take(20);
        for w in shown {
            text.push_str(&format!(
                "`#{}` {} · by {}, {}\n",
                w.id,
                cut(&w.reason, 150),
                mention::member(&w.by),
                duration::ago(w.at, at)
            ));
        }
        if warns.list.len() > 20 {
            text.push_str("…and older ones.\n");
        }
        let _ = ctx.reply_ephemeral(cut(&text, 3900));
    }

    fn clear_warnings(&self, ctx: &Context, command: &CommandData) {
        let Some(target) = Self::target(command, "member") else {
            let _ = ctx.reply_ephemeral("Pick a member.");
            return;
        };
        let key = warns_key(&target.member_id);
        let mut warns: Warnings = load(&key).unwrap_or_default();
        let (title, answer) = match command.int("warning") {
            Some(n) => {
                let removed = u32::try_from(n).is_ok_and(|n| warns.remove(n));
                if !removed {
                    let _ = ctx
                        .reply_ephemeral(format!("{} has no warning #{n}.", target.display_name));
                    return;
                }
                (
                    format!("Warning #{n} removed"),
                    format!("Removed warning #{n} of {}.", target.display_name),
                )
            }
            None => {
                let n = warns.list.len();
                warns.list.clear();
                (
                    "Warnings cleared".to_owned(),
                    format!("Cleared {n} warning(s) of {}.", target.display_name),
                )
            }
        };
        let saved = if warns.list.is_empty() {
            storage::delete(&key).map_err(|e| e.code)
        } else {
            store(&key, &warns)
        };
        if let Err(code) = saved {
            log_info!("warnings not saved: {code}");
            let _ =
                ctx.reply_ephemeral("I couldn't save that (my storage is full or not granted).");
            return;
        }
        self.log(entry(
            &title,
            BLUE,
            &[
                ("Member", mention::member(&target.member_id)),
                ("Moderator", mention::member(&ctx.member.member_id)),
                ("Warnings left", warns.list.len().to_string()),
            ],
        ));
        let _ = ctx.reply_ephemeral(answer);
    }

    // ---- timeouts, kicks, bans -------------------------------------------------------

    fn timeout(&mut self, ctx: &Context, command: &CommandData, lift: bool) {
        let Some(target) = Self::target(command, "member") else {
            let _ = ctx.reply_ephemeral("Pick a member.");
            return;
        };
        if !self.may_act(ctx, &target) {
            return;
        }
        let reason = match settings::check_reason(command.str("reason")) {
            Ok(r) => r,
            Err(why) => {
                let _ = ctx.reply_ephemeral(format!("I can't use that reason: {why}."));
                return;
            }
        };
        let secs = if lift {
            None
        } else {
            match duration::parse(command.str("duration").unwrap_or_default()) {
                Ok(s) => Some(s),
                Err(why) => {
                    let _ = ctx.reply_ephemeral(format!("How long? {why}."));
                    return;
                }
            }
        };
        let until = secs.map(|s| now() + s * 1000);
        if let Err(e) = community::timeout(&target.member_id, until, reason.as_deref()) {
            let what = if lift {
                "lift their timeout"
            } else {
                "time them out"
            };
            let _ = ctx.reply_ephemeral(refused(what, &e, "Timeout members"));
            return;
        }
        self.timed_out.insert(target.member_id.clone(), now());
        let (title, color, answer) = match secs {
            Some(s) => {
                let words = duration::say(s);
                let because = reason
                    .as_deref()
                    .map(|r| format!(": {r}"))
                    .unwrap_or_default();
                self.notify(
                    &target.member_id,
                    format!("You are timed out for {words}{because}"),
                );
                (
                    format!("Timed out for {words}"),
                    ORANGE,
                    format!("Timed out {} for {words}.", target.display_name),
                )
            }
            None => (
                "Timeout lifted".to_owned(),
                GREEN,
                format!("{} is no longer timed out.", target.display_name),
            ),
        };
        self.log(entry(
            &title,
            color,
            &[
                ("Member", mention::member(&target.member_id)),
                ("Moderator", mention::member(&ctx.member.member_id)),
                ("Reason", reason_line(reason.as_deref())),
            ],
        ));
        let _ = ctx.reply_ephemeral(answer);
    }

    fn kick_or_ban(&mut self, ctx: &Context, command: &CommandData, ban: bool) {
        let Some(target) = Self::target(command, "member") else {
            let _ = ctx.reply_ephemeral("Pick a member.");
            return;
        };
        if !self.may_act(ctx, &target) {
            return;
        }
        let reason = match settings::check_reason(command.str("reason")) {
            Ok(r) => r,
            Err(why) => {
                let _ = ctx.reply_ephemeral(format!("I can't use that reason: {why}."));
                return;
            }
        };
        let because = reason
            .as_deref()
            .map(|r| format!(": {r}"))
            .unwrap_or_default();
        // Told first: once they are out, a direct message may no longer reach them.
        let told = if ban {
            self.notify(
                &target.member_id,
                format!("You were banned from the community{because}"),
            )
        } else {
            self.notify(
                &target.member_id,
                format!(
                    "You were removed from the community{because}. You can join again with a \
                     new invitation."
                ),
            )
        };
        let delete = settings::ban_delete_secs(command.str("delete_messages"));
        let done = if ban {
            moderation::ban(&target.member_id, reason.as_deref(), delete)
        } else {
            community::kick(&target.member_id, reason.as_deref())
        };
        if let Err(e) = done {
            let (what, perm) = if ban {
                ("ban them", "Ban members")
            } else {
                ("kick them", "Kick members")
            };
            let mut text = refused(what, &e, perm);
            if told {
                text.push_str(" (They already got the direct message.)");
            }
            let _ = ctx.reply_ephemeral(text);
            return;
        }
        let mut lines = vec![
            (
                "Member",
                format!(
                    "{} ({})",
                    mention::member(&target.member_id),
                    target.display_name
                ),
            ),
            ("Moderator", mention::member(&ctx.member.member_id)),
            ("Reason", reason_line(reason.as_deref())),
        ];
        if ban {
            if let Some(s) = delete {
                lines.push((
                    "Messages deleted",
                    format!("the last {}", duration::say(u64::from(s))),
                ));
            }
            self.remember_ban(BanRecord {
                member: target.member_id.clone(),
                name: Some(target.display_name.clone()),
                reason: reason.clone(),
                at: now(),
                by_me: true,
            });
        }
        let (title, color) = if ban {
            ("Banned", RED)
        } else {
            ("Kicked", ORANGE)
        };
        self.log(entry(title, color, &lines));
        let verb = if ban { "Banned" } else { "Kicked" };
        let _ = ctx.reply_ephemeral(format!("{verb} {}.", target.display_name));
    }

    fn remember_ban(&self, record: BanRecord) {
        let mut bans: Vec<BanRecord> = load(BANS_KEY).unwrap_or_default();
        bans.retain(|b| b.member != record.member);
        bans.push(record);
        let extra = bans.len().saturating_sub(BANS_KEPT);
        bans.drain(..extra);
        if let Err(code) = store(BANS_KEY, &bans) {
            log_info!("ban list not saved: {code}");
        }
    }

    fn forget_ban(member: &str) {
        let mut bans: Vec<BanRecord> = load(BANS_KEY).unwrap_or_default();
        let before = bans.len();
        bans.retain(|b| b.member != member);
        if bans.len() != before
            && let Err(code) = store(BANS_KEY, &bans)
        {
            log_info!("ban list not saved: {code}");
        }
    }

    fn unban(&self, ctx: &Context, command: &CommandData) {
        let Some(member) = command.str("member").and_then(settings::member_id) else {
            let _ = ctx
                .reply_ephemeral("Pick a banned member from the list, or paste their member id.");
            return;
        };
        let bans: Vec<BanRecord> = load(BANS_KEY).unwrap_or_default();
        if bans.iter().any(|b| b.member == member && b.by_me) {
            let _ = ctx.reply_ephemeral(
                "I banned them, and the host never lets a bot lift its own bans. The owner, or a \
                 moderator ranked above me, can lift it in the app.",
            );
            return;
        }
        let reason = match settings::check_reason(command.str("reason")) {
            Ok(r) => r,
            Err(why) => {
                let _ = ctx.reply_ephemeral(format!("I can't use that reason: {why}."));
                return;
            }
        };
        if let Err(e) = moderation::unban(&member, reason.as_deref()) {
            let text = if e.code == "FORBIDDEN" {
                "I couldn't lift that ban: the host refused. I can only lift bans made by members \
                 ranked below me (not my own), and I need the Ban members permission."
                    .to_owned()
            } else {
                refused("lift that ban", &e, "Ban members")
            };
            let _ = ctx.reply_ephemeral(text);
            return;
        }
        Self::forget_ban(&member);
        self.log(entry(
            "Unbanned",
            GREEN,
            &[
                ("Member", mention::member(&member)),
                ("Moderator", mention::member(&ctx.member.member_id)),
                ("Reason", reason_line(reason.as_deref())),
            ],
        ));
        let _ = ctx.reply_ephemeral(format!(
            "Lifted the ban of {}. They can join again with an invitation.",
            mention::member(&member)
        ));
    }

    // ---- purge ---------------------------------------------------------------------

    fn purge(&mut self, ctx: &Context, command: &CommandData) {
        let n = command.int("count").unwrap_or(0);
        let Ok(n) = usize::try_from(n) else {
            let _ = ctx.reply_ephemeral("Pick how many: 1 to 100.");
            return;
        };
        if !(1..=moderation::BULK_MAX).contains(&n) {
            let _ = ctx.reply_ephemeral("Pick how many: 1 to 100.");
            return;
        }
        let from = match command.value("member") {
            Some(OptionValue::Id(id)) => Some(id.clone()),
            _ => None,
        };
        let _ = ctx.defer(true);
        let owner = self.settings.owner.clone();
        let channel = ctx.channel_id.clone();
        let mut ids = Vec::new();
        let mut before = None;
        for _ in 0..PURGE_PAGES {
            let mut page = match messages::history(&channel, before, 100) {
                Ok(p) => p,
                Err(e) => {
                    let _ =
                        ctx.edit_original(refused("read this channel", &e, "Read message history"));
                    return;
                }
            };
            let Some(oldest) = page.iter().map(|m| m.sequence).min() else {
                break;
            };
            before = Some(oldest);
            let last = page.len() < 100;
            page.sort_by_key(|m| std::cmp::Reverse(m.sequence));
            ids.extend(
                page.into_iter()
                    .filter(|m| from.as_deref().is_none_or(|f| m.author_id == f))
                    // The host never lets anyone delete the owner's messages.
                    .filter(|m| owner.as_deref() != Some(m.author_id.as_str()))
                    .map(|m| m.message_id)
                    .take(n - ids.len()),
            );
            if ids.len() >= n || last {
                break;
            }
        }
        if ids.is_empty() {
            let _ = ctx.edit_original("There was nothing to delete.");
            return;
        }
        self.purged.insert(channel.clone(), now());
        match moderation::bulk_delete(&channel, &ids) {
            Ok(gone) => {
                let mut lines = vec![
                    ("Channel", format!("<#{channel}>")),
                    ("Moderator", mention::member(&ctx.member.member_id)),
                ];
                if let Some(f) = &from {
                    lines.push(("From", mention::member(f)));
                }
                self.log(entry(
                    &format!(
                        "Purged {} message{}",
                        gone.len(),
                        if gone.len() == 1 { "" } else { "s" }
                    ),
                    VIOLET,
                    &lines,
                ));
                let _ = ctx.edit_original(format!("Deleted {} message(s).", gone.len()));
            }
            Err(e) => {
                let text = if e.code == "FORBIDDEN" {
                    "I couldn't delete them: the host refused. I can't delete the owner's \
                     messages (pick a `member`, or have the owner use `/mod-settings show` once \
                     so I skip theirs), and I need the Manage messages permission."
                        .to_owned()
                } else {
                    refused("delete them", &e, "Manage messages")
                };
                let _ = ctx.edit_original(text);
            }
        }
    }

    // ---- settings ------------------------------------------------------------------

    fn mod_settings(&mut self, ctx: &Context, command: &CommandData) {
        // Only the owner can use this command, so whoever does is the owner.
        let mut next = self.settings.clone();
        next.owner = Some(ctx.member.member_id.clone());
        let sub = command.sub_command.as_deref().unwrap_or_default();
        let answer = match sub {
            "log-channel" => {
                let Some(OptionValue::Id(id)) = command.value("channel") else {
                    let _ = ctx.reply_ephemeral("Pick a channel.");
                    return;
                };
                next.log_channel_name = command
                    .resolved
                    .channels
                    .iter()
                    .find(|c| &c.channel_id == id)
                    .map(|c| c.name.clone());
                next.log_channel = Some(id.clone());
                format!(
                    "The mod log goes to {}. Make sure only moderators can see it.",
                    next.log_label()
                )
            }
            "log-off" => {
                next.log_channel = None;
                next.log_channel_name = None;
                "The mod log is off.".to_owned()
            }
            "escalation" => {
                let at = command.int("warnings").unwrap_or(0);
                let Ok(at) = u32::try_from(at) else {
                    let _ = ctx.reply_ephemeral("Pick 0 (off) to 20 warnings.");
                    return;
                };
                if at > 20 {
                    let _ = ctx.reply_ephemeral("Pick 0 (off) to 20 warnings.");
                    return;
                }
                if let Some(text) = command.str("timeout") {
                    match duration::parse(text) {
                        Ok(s) => next.escalate_secs = s,
                        Err(why) => {
                            let _ = ctx.reply_ephemeral(format!("How long a timeout? {why}."));
                            return;
                        }
                    }
                }
                next.escalate_at = at;
                if at == 0 {
                    "Warnings no longer lead to a timeout.".to_owned()
                } else {
                    format!(
                        "Every {at} warnings, the member is timed out for {}.",
                        duration::say(next.escalate_secs)
                    )
                }
            }
            "notify" => {
                next.notify = command.bool("on").unwrap_or(true);
                if next.notify {
                    "Members are told by direct message when they are warned, timed out, kicked \
                     or banned (unless they turned off messages from bots)."
                        .to_owned()
                } else {
                    "Members are no longer told by direct message.".to_owned()
                }
            }
            "log-edits" => {
                next.log_edits = command.bool("on").unwrap_or(true);
                format!(
                    "Edits are {}logged.",
                    if next.log_edits { "" } else { "no longer " }
                )
            }
            "log-deletes" => {
                next.log_deletes = command.bool("on").unwrap_or(true);
                format!(
                    "Deletions are {}logged.",
                    if next.log_deletes { "" } else { "no longer " }
                )
            }
            "show" => describe(&next),
            _ => return,
        };
        let first_log = sub == "log-channel";
        match store(SETTINGS_KEY, &next) {
            Ok(()) => self.settings = next,
            Err(code) => {
                log_info!("settings not saved: {code}");
                let _ = ctx
                    .reply_ephemeral("I couldn't save that (my storage is full or not granted).");
                return;
            }
        }
        let _ = ctx.reply_ephemeral(answer);
        if first_log
            && self
                .log(entry(
                    "Mod log",
                    GRAY,
                    &[("Started by", mention::member(&ctx.member.member_id))],
                ))
                .is_none()
        {
            let _ = ctx.followup(
                Reply::new()
                    .content(format!(
                        "I couldn't post in {}: check that I can see it, send messages and embed \
                         links there.",
                        self.settings.log_label()
                    ))
                    .ephemeral(),
            );
        }
    }

    // ---- logged events -----------------------------------------------------------------

    /// Takes the text out of the edit entries that quote `message`, now that it is gone.
    fn take_back(message: &str) {
        let key = edit_key(message);
        let Some(entries) = load::<Vec<EditEntry>>(&key) else {
            return;
        };
        for e in &entries {
            if let Err(err) = messages::edit(&e.log_channel, &e.log_message, &redacted(e).build()) {
                log_info!("edit entry not taken back: {}", err.code);
            }
        }
        let _ = storage::delete(&key);
    }

    /// Remembers an edit entry, so its text can be taken back; past [`EDITS_KEPT`], the
    /// oldest entries lose their text now.
    fn keep_edit_entry(message: &str, entry: EditEntry) {
        let key = edit_key(message);
        let mut entries: Vec<EditEntry> = load(&key).unwrap_or_default();
        entries.push(entry);
        if let Err(code) = store(&key, &entries) {
            log_info!("edit entry not kept: {code}");
            return;
        }
        let mut ring: VecDeque<String> = load(EDIT_RING_KEY).unwrap_or_default();
        ring.retain(|m| m != message);
        ring.push_back(message.to_owned());
        while ring.len() > EDITS_KEPT {
            if let Some(old) = ring.pop_front() {
                Self::take_back(&old);
            }
        }
        if let Err(code) = store(EDIT_RING_KEY, &ring) {
            log_info!("edit list not saved: {code}");
        }
    }

    fn logs_channel(&self, channel: &str) -> bool {
        self.settings.log_channel.as_deref() == Some(channel)
    }
}

impl Bot for Moderation {
    fn on_start(&mut self, _: &Config) {
        self.settings = load(SETTINGS_KEY).unwrap_or_default();
    }

    fn on_ready(&mut self, _: EventContext, me: Ready) {
        self.me = Some(me.member_id);
    }

    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        let member =
            |what: &str| CommandOptionBuilder::new(OptionKind::User, "member", what).required();
        let reason = |what: &str| CommandOptionBuilder::string("reason", what).length(1, 512);
        vec![
            SlashCommand::new("warn", "Warn a member; the warning is kept")
                .default_member_permissions(TIMEOUT_MEMBERS)
                .option(member("Who to warn"))
                .option(reason("Why (kept with the warning)").required())
                .build(),
            SlashCommand::new("warnings", "A member's warnings")
                .default_member_permissions(TIMEOUT_MEMBERS)
                .option(member("Whose warnings"))
                .build(),
            SlashCommand::new("clearwarns", "Clear a member's warnings, or one of them")
                .default_member_permissions(TIMEOUT_MEMBERS)
                .option(member("Whose warnings"))
                .option(
                    CommandOptionBuilder::integer("warning", "The number of one warning (all if empty)")
                        .range(1.0, 1e9),
                )
                .build(),
            SlashCommand::new("timeout", "Time a member out: they can read but not talk")
                .default_member_permissions(TIMEOUT_MEMBERS)
                .option(member("Who to time out"))
                .option(
                    CommandOptionBuilder::string("duration", "How long, like 10m, 2h or 1d (28d at most)")
                        .required()
                        .length(1, 40),
                )
                .option(reason("Why"))
                .build(),
            SlashCommand::new("untimeout", "Lift a member's timeout")
                .default_member_permissions(TIMEOUT_MEMBERS)
                .option(member("Whose timeout"))
                .option(reason("Why"))
                .build(),
            SlashCommand::new("kick", "Remove a member (they can join again with an invitation)")
                .default_member_permissions(KICK_MEMBERS)
                .option(member("Who to kick"))
                .option(reason("Why"))
                .build(),
            SlashCommand::new("ban", "Ban a member")
                .default_member_permissions(BAN_MEMBERS)
                .option(member("Who to ban"))
                .option(reason("Why"))
                .option(
                    CommandOptionBuilder::string("delete_messages", "Also delete their recent messages")
                        .choice("none", "none")
                        .choice("the last hour", "1h")
                        .choice("the last day", "1d")
                        .choice("the last 7 days", "7d"),
                )
                .build(),
            SlashCommand::new("unban", "Lift a ban")
                .default_member_permissions(BAN_MEMBERS)
                .option(
                    CommandOptionBuilder::string("member", "The banned member (pick, or paste their id)")
                        .required()
                        .autocomplete(),
                )
                .option(reason("Why"))
                .build(),
            SlashCommand::new("purge", "Delete the most recent messages here (up to 100)")
                .default_member_permissions(MANAGE_MESSAGES)
                .option(
                    CommandOptionBuilder::integer("count", "How many, 1 to 100")
                        .required()
                        .range(1.0, 100.0),
                )
                .option(CommandOptionBuilder::new(
                    OptionKind::User,
                    "member",
                    "Only this member's messages",
                ))
                .build(),
            SlashCommand::new("mod-settings", "Set up the moderation bot (owner only)")
                .default_member_permissions(OWNER_ONLY)
                .sub_command(
                    SubCommand::new("log-channel", "Keep the mod log in this channel").option(
                        CommandOptionBuilder::new(OptionKind::Channel, "channel", "The mod-log channel")
                            .required(),
                    ),
                )
                .sub_command(SubCommand::new("log-off", "Stop the mod log"))
                .sub_command(
                    SubCommand::new("escalation", "Time members out after a number of warnings")
                        .option(
                            CommandOptionBuilder::integer("warnings", "Every this many warnings (0: off)")
                                .required()
                                .range(0.0, 20.0),
                        )
                        .option(
                            CommandOptionBuilder::string("timeout", "For how long, like 1h (1h if empty)")
                                .length(1, 40),
                        ),
                )
                .sub_command(
                    SubCommand::new("notify", "Tell members by direct message when they are warned, timed out, kicked or banned")
                        .option(
                            CommandOptionBuilder::new(OptionKind::Boolean, "on", "On or off")
                                .required(),
                        ),
                )
                .sub_command(
                    SubCommand::new("log-edits", "Log edited messages, with the text before and after")
                        .option(
                            CommandOptionBuilder::new(OptionKind::Boolean, "on", "On or off")
                                .required(),
                        ),
                )
                .sub_command(
                    SubCommand::new("log-deletes", "Log deleted messages (who and where, never the text)")
                        .option(
                            CommandOptionBuilder::new(OptionKind::Boolean, "on", "On or off")
                                .required(),
                        ),
                )
                .sub_command(SubCommand::new("show", "Show the settings"))
                .build(),
        ]
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        match command.name.as_str() {
            "warn" => self.warn(&ctx, &command),
            "warnings" => Self::warnings(&ctx, &command),
            "clearwarns" => self.clear_warnings(&ctx, &command),
            "timeout" => self.timeout(&ctx, &command, false),
            "untimeout" => self.timeout(&ctx, &command, true),
            "kick" => self.kick_or_ban(&ctx, &command, false),
            "ban" => self.kick_or_ban(&ctx, &command, true),
            "unban" => self.unban(&ctx, &command),
            "purge" => self.purge(&ctx, &command),
            "mod-settings" => self.mod_settings(&ctx, &command),
            _ => {}
        }
    }

    fn on_autocomplete(&mut self, _: Context, command: CommandData) -> Vec<Choice> {
        if command.name != "unban" {
            return Vec::new();
        }
        let typed = match command.focused() {
            Some((_, OptionValue::Text(t))) => t.to_lowercase(),
            _ => String::new(),
        };
        let bans: Vec<BanRecord> = load(BANS_KEY).unwrap_or_default();
        bans.iter()
            .rev()
            .filter_map(|b| {
                let name = b
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("member {}", cut(&b.member, 9)));
                let label = match &b.reason {
                    Some(r) => format!("{name} · {r}"),
                    None => name,
                };
                let hay = format!("{} {}", label.to_lowercase(), b.member.to_lowercase());
                hay.contains(&typed)
                    .then(|| text_choice(cut(&label, 100), b.member.clone()))
            })
            .take(25)
            .collect()
    }

    fn on_message_create(&mut self, _: EventContext, message: Message, is_dm: bool) {
        if !is_dm {
            self.remember_author(&message);
        }
    }

    fn on_message_update(
        &mut self,
        ctx: EventContext,
        before: Option<String>,
        message: Message,
        is_dm: bool,
    ) {
        if is_dm
            || !self.settings.log_edits
            || self.logs_channel(&message.channel_id)
            || ctx.is_me(&message.author_id)
        {
            return;
        }
        // The text before is there only when the bot may read the message whole.
        let Some(before) = before else { return };
        if before == message.content {
            return; // a link preview or an embed changed, not the text
        }
        let logged = self.log(entry(
            "Message edited",
            BLUE,
            &[
                ("Member", mention::member(&message.author_id)),
                ("Channel", format!("<#{}>", message.channel_id)),
                ("Before", format!("\n{}", quote(&before))),
                ("After", format!("\n{}", quote(&message.content))),
            ],
        ));
        if let Some((log_channel, log_message)) = logged {
            Self::keep_edit_entry(
                &message.message_id,
                EditEntry {
                    log_channel,
                    log_message,
                    author: message.author_id.clone(),
                    channel: message.channel_id.clone(),
                },
            );
        }
    }

    fn on_message_delete(&mut self, ctx: EventContext, channel_id: String, message_id: String) {
        Self::take_back(&message_id);
        let author = self.authors.remove(&message_id).map(|(a, _)| a);
        if !self.settings.log_deletes
            || self.logs_channel(&channel_id)
            || author.as_deref().is_some_and(|a| ctx.is_me(a))
        {
            return;
        }
        let who = author.as_deref().map_or(
            "*(not known: sent before I started)*".to_owned(),
            mention::member,
        );
        self.log(entry(
            "Message deleted",
            GRAY,
            &[("Author", who), ("Channel", format!("<#{channel_id}>"))],
        ));
    }

    fn on_message_delete_bulk(&mut self, _: EventContext, channel_id: String, ids: Vec<String>) {
        for id in &ids {
            Self::take_back(id);
            self.authors.remove(id);
        }
        let ours = self
            .purged
            .get(&channel_id)
            .is_some_and(|&at| now().saturating_sub(at) < OWN_ACTION_MS);
        if ours || !self.settings.log_deletes || self.logs_channel(&channel_id) {
            return;
        }
        self.log(entry(
            &format!("{} messages deleted", ids.len()),
            GRAY,
            &[("Channel", format!("<#{channel_id}>"))],
        ));
    }

    fn on_member_ban(&mut self, _: EventContext, ban: MemberBan) {
        if ban.by.is_some() && ban.by == self.me {
            return; // logged when the bot did it
        }
        self.remember_ban(BanRecord {
            member: ban.member_id.clone(),
            name: None,
            reason: ban.reason.clone(),
            at: now(),
            by_me: false,
        });
        let by = ban
            .by
            .as_deref()
            .map_or("the host".to_owned(), mention::member);
        self.log(entry(
            "Banned",
            RED,
            &[
                ("Member", mention::member(&ban.member_id)),
                ("By", by),
                ("Reason", reason_line(ban.reason.as_deref())),
            ],
        ));
    }

    fn on_member_unban(&mut self, _: EventContext, unban: MemberUnban) {
        Self::forget_ban(&unban.member_id);
        if unban.by.is_some() && unban.by == self.me {
            return;
        }
        let by = unban
            .by
            .as_deref()
            .map_or("the host".to_owned(), mention::member);
        self.log(entry(
            "Unbanned",
            GREEN,
            &[
                ("Member", mention::member(&unban.member_id)),
                ("By", by),
                ("Reason", reason_line(unban.reason.as_deref())),
            ],
        ));
    }

    fn on_member_timeout(&mut self, _: EventContext, timeout: MemberTimeout) {
        let at = now();
        self.timed_out
            .retain(|_, t| at.saturating_sub(*t) < OWN_ACTION_MS);
        if self.timed_out.contains_key(&timeout.member_id) {
            return;
        }
        let (title, color) = match timeout.until {
            Some(until) if until > at => (
                format!(
                    "Timed out for {}",
                    duration::say(until.saturating_sub(at) / 1000)
                ),
                ORANGE,
            ),
            _ => ("Timeout ended".to_owned(), GREEN),
        };
        self.log(entry(
            &title,
            color,
            &[
                ("Member", mention::member(&timeout.member_id)),
                ("By", "someone else, not through me".to_owned()),
            ],
        ));
    }
}

export_bot!(Moderation);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_and_cuts() {
        assert_eq!(quote("a\nb"), "> a\n> b");
        assert_eq!(quote(" "), "> *(no text)*");
        let long = "x".repeat(QUOTE_MAX + 50);
        assert_eq!(quote(&long).chars().count(), QUOTE_MAX + 2);
        assert_eq!(cut("abc", 2), "a…");
        assert_eq!(cut("ab", 2), "ab");
    }

    #[test]
    fn refusals_read_as_sentences() {
        let e = HostError {
            code: "FORBIDDEN".into(),
            detail: None,
            retry_after_ms: None,
        };
        let text = refused("ban them", &e, "Ban members");
        assert!(text.starts_with("I couldn't ban them"));
        assert!(text.contains("Ban members"));
    }

    #[test]
    fn settings_read_back() {
        let s = Settings {
            escalate_at: 3,
            ..Settings::default()
        };
        let text = describe(&s);
        assert!(text.contains("**Mod log:** off"));
        assert!(text.contains("every 3 warnings, a timeout of 1 hour"));
        assert!(text.contains("**Log edits:** on"));
    }
}
