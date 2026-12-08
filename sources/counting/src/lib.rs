//! Counting: members count up one number at a time in a channel moderators pick. A wrong
//! number, or the same member counting twice in a row, breaks the streak, and the count starts
//! again from 1; the bot says who broke it, at what number. Anything that isn't a number is
//! deleted, so the channel stays a column of numbers. Every multiple of 1000 gets 🎉 and is
//! remembered as a milestone. The bot keeps the current count and the community's best. `/counting status` is for everyone; `/counting-admin` (members who can
//! manage messages) picks the channel and resets or repairs the count.
//!
//! It reads only what is posted in the counting channel, and keeps no message text: only the
//! count, who counted last and the id of their message.

pub mod game;

use std::collections::HashMap;

use zaun_bot::prelude::*;
use zaun_bot::storage;
use zaun_bot::types::{OptionKind, OptionValue};

use game::{Game, Outcome, Why, parse_number};

/// `MANAGE_MESSAGES`: moderators see `/counting-admin`.
const MANAGE_MESSAGES: u64 = 1 << 18;
const KEY: &str = "game";
/// The reaction on every multiple of 1000.
const MILESTONE_EMOJI: &str = "🎉";
/// The highest count a moderator may set.
const MAX_SET: i64 = 1_000_000_000_000;

#[derive(Default)]
struct Counting {
    game: Game,
    /// Members known to be bots (true) or people (false); bots never count.
    bots: HashMap<String, bool>,
}

fn load() -> Game {
    storage::get(KEY)
        .ok()
        .flatten()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn status(g: &Game) -> String {
    let Some(_) = g.channel else {
        return format!(
            "Counting is off. A moderator turns it on with `/counting-admin set-channel`.\n\
             The best so far is **{}**.",
            g.best
        );
    };
    let last = g
        .last_member
        .as_deref()
        .map_or("nobody yet".to_owned(), mention::member);
    let milestones = if g.milestones.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = g
            .milestones
            .iter()
            .rev()
            .take(5)
            .map(|m| format!("**{}** by {}", m.count, mention::member(&m.member)))
            .collect();
        format!("Milestones: {}\n", list.join(", "))
    };
    format!(
        "**Counting** in {}\n\
         Current count: **{}** (the next number is **{}**)\n\
         Best: **{}**\n\
         Last counted by: {last}\n\
         {milestones}\
         Streaks broken: {}\n\n\
         One number at a time, one more than the last; nobody counts twice in a row. A wrong \
         number starts the count again from 1. Messages that aren't just a number are deleted.",
        g.channel_label(),
        g.count,
        g.next(),
        g.best,
        g.breaks,
    )
}

/// The message posted when a streak breaks.
fn broken_text(who: &str, at: u64, expected: u64, why: &Why) -> String {
    let who = mention::member(who);
    if at == 0 {
        return format!("{who}, the count starts at **1**.");
    }
    let reason = match why {
        Why::Wrong { said } => format!("the next number was **{expected}**, not {said}"),
        Why::Twice => "nobody counts twice in a row".to_owned(),
    };
    format!("{who} broke the streak at **{at}**: {reason}. Start again from **1**.")
}

impl Counting {
    fn save(&self) {
        match serde_json::to_vec(&self.game) {
            Ok(bytes) => {
                if let Err(e) = storage::set(KEY, &bytes) {
                    log_info!("game not saved: {}", e.code);
                }
            }
            Err(e) => log_info!("game not saved: {e}"),
        }
    }

    fn is_counting_channel(&self, channel_id: &str) -> bool {
        self.game.channel.as_deref() == Some(channel_id)
    }

    /// Whether `member_id` is a bot (looked up once; unknown means a person).
    fn is_bot(&mut self, member_id: &str) -> bool {
        if let Some(&bot) = self.bots.get(member_id) {
            return bot;
        }
        let bot = zaun_bot::community::get_member(member_id).is_ok_and(|m| m.is_bot());
        if self.bots.len() > 10_000 {
            self.bots.clear();
        }
        self.bots.insert(member_id.to_owned(), bot);
        bot
    }

    /// Deletes a message that doesn't belong in the counting channel.
    fn remove(message: &Message) {
        if let Err(e) = message.delete() {
            log_info!("could not delete a message that isn't a number: {}", e.code);
        }
    }

    /// Says in the counting channel that the message holding the count went away or changed.
    fn count_message_gone(&mut self, ctx: &EventContext, verb: &str) {
        let Some(channel) = self.game.channel.clone() else {
            return;
        };
        let who = self
            .game
            .last_member
            .as_deref()
            .map_or("Someone".to_owned(), mention::member);
        let (count, next) = (self.game.count, self.game.next());
        // Said once per message: a later edit of the same message changes nothing.
        self.game.last_message = None;
        self.save();
        let text = format!(
            "{who} {verb} their number **{count}**. The count is still **{count}**: the next \
             number is **{next}**."
        );
        if let Err(e) = ctx.send(&channel, Reply::new().content(text).silent()) {
            log_info!("no notice in the counting channel: {}", e.code);
        }
    }

    fn admin(&mut self, ctx: &Context, command: &CommandData) {
        let sub = command.sub_command.as_deref().unwrap_or_default();
        let mod_ = mention::member(&ctx.member.member_id);
        // (answer to the moderator, notice for the counting channel)
        let (answer, notice) = match sub {
            "set-channel" => {
                let Some(OptionValue::Id(id)) = command.value("channel") else {
                    let _ = ctx.reply_ephemeral("Pick a channel.");
                    return;
                };
                self.game.channel_name = command
                    .resolved
                    .channels
                    .iter()
                    .find(|c| &c.channel_id == id)
                    .map(|c| c.name.clone());
                self.game.channel = Some(id.clone());
                (
                    format!(
                        "Counting happens in {} now. The count is **{}**.",
                        self.game.channel_label(),
                        self.game.count
                    ),
                    Some(format!(
                        "Counting happens here! One number each, one more than the last. The \
                         next number is **{}**.",
                        self.game.next()
                    )),
                )
            }
            "reset" => {
                let was = self.game.count;
                self.game.restart();
                (
                    format!("The count was **{was}**; it starts again from 1."),
                    Some(format!(
                        "{mod_} reset the count (it was **{was}**). Start again from **1**."
                    )),
                )
            }
            "set-count" => {
                let n = command.int("count").unwrap_or(-1);
                if !(0..=MAX_SET).contains(&n) {
                    let _ = ctx.reply_ephemeral(format!("Pick a count from 0 to {MAX_SET}."));
                    return;
                }
                #[allow(clippy::cast_sign_loss)] // checked above
                self.game.set_count(n as u64);
                (
                    format!("The count is **{n}** now."),
                    Some(format!(
                        "{mod_} set the count to **{n}**. The next number is **{}**.",
                        self.game.next()
                    )),
                )
            }
            "off" => {
                let label = self.game.channel_label();
                self.game.channel = None;
                self.game.channel_name = None;
                (
                    format!(
                        "Counting in {label} is off. The count (**{}**) and the best (**{}**) \
                         are kept.",
                        self.game.count, self.game.best
                    ),
                    None,
                )
            }
            _ => return,
        };
        self.save();
        let _ = ctx.reply_ephemeral(answer);
        if let (Some(text), Some(channel)) = (notice, self.game.channel.as_deref())
            && let Err(e) = zaun_bot::messages::send(
                channel,
                &Reply::new().content(text).silent().build(),
                None,
            )
        {
            let _ = ctx.followup(
                Reply::new()
                    .content(format!(
                        "I couldn't post in {} ({}). Check that I can see it and send messages \
                         there.",
                        self.game.channel_label(),
                        e.code
                    ))
                    .ephemeral(),
            );
        }
    }
}

impl Bot for Counting {
    fn on_start(&mut self, _: &Config) {
        self.game = load();
    }

    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        vec![
            SlashCommand::new("counting", "The counting game")
                .sub_command(SubCommand::new(
                    "status",
                    "The current count, the best and who counted last",
                ))
                .build(),
            SlashCommand::new("counting-admin", "Set up the counting game")
                .default_member_permissions(MANAGE_MESSAGES)
                .sub_command(
                    SubCommand::new("set-channel", "Count in this channel").option(
                        CommandOptionBuilder::new(
                            OptionKind::Channel,
                            "channel",
                            "The counting channel",
                        )
                        .required(),
                    ),
                )
                .sub_command(SubCommand::new("reset", "Start the count again from 1"))
                .sub_command(
                    SubCommand::new("set-count", "Set the count by hand, to repair it").option(
                        CommandOptionBuilder::integer(
                            "count",
                            "The count; the next number is one more",
                        )
                        .required()
                        .range(0.0, 1e12),
                    ),
                )
                .sub_command(SubCommand::new(
                    "off",
                    "Stop counting (the count and the best are kept)",
                ))
                .build(),
        ]
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        match command.name.as_str() {
            "counting" => {
                let _ = ctx.reply_ephemeral(Reply::new().content(status(&self.game)));
            }
            "counting-admin" => self.admin(&ctx, &command),
            _ => {}
        }
    }

    fn on_message_create(&mut self, ctx: EventContext, message: Message, is_dm: bool) {
        if is_dm
            || !self.is_counting_channel(&message.channel_id)
            || ctx.is_me(&message.author_id)
            || message.interaction.is_some()
        {
            return;
        }
        // Without `message_content` every message reads empty, so empty text is judged only
        // when the message carries files (a picture alone is not a number). A sticker alone
        // carries neither and stays.
        if message.content.trim().is_empty() && message.attachments.is_empty() {
            return;
        }
        if self.is_bot(&message.author_id) {
            return;
        }
        let number = parse_number(&message.content);
        let outcome = self.game.play(
            &message.author_id,
            &message.message_id,
            number,
            message.created_at,
        );
        match outcome {
            Outcome::NotANumber | Outcome::Late => Self::remove(&message),
            Outcome::Counted { milestone, .. } => {
                self.save();
                // The only reaction: a multiple of 1000. (Bots cannot pin messages yet; a
                // moderator pins it by hand.)
                if milestone && let Err(e) = message.react(MILESTONE_EMOJI) {
                    log_info!("no milestone reaction: {}", e.code);
                }
            }
            Outcome::Broken { at, expected, why } => {
                self.save();
                let text = broken_text(&message.author_id, at, expected, &why);
                if let Err(e) = ctx.reply_to(&message, Reply::new().content(text).silent()) {
                    log_info!("no streak notice: {}", e.code);
                }
            }
        }
    }

    fn on_message_update(
        &mut self,
        ctx: EventContext,
        _before: Option<String>,
        message: Message,
        _is_dm: bool,
    ) {
        if !self.is_counting_channel(&message.channel_id) || ctx.is_me(&message.author_id) {
            return;
        }
        let number = parse_number(&message.content);
        if self.game.holds_count(&message.message_id) && number != Some(self.game.count) {
            self.count_message_gone(&ctx, "edited");
        }
        // A number edited into words is words: they go, like any other.
        if number.is_none() && !message.content.trim().is_empty() {
            Self::remove(&message);
        }
    }

    fn on_message_delete(&mut self, ctx: EventContext, channel_id: String, message_id: String) {
        if self.is_counting_channel(&channel_id) && self.game.holds_count(&message_id) {
            self.count_message_gone(&ctx, "deleted");
        }
    }

    fn on_message_delete_bulk(&mut self, ctx: EventContext, channel_id: String, ids: Vec<String>) {
        if self.is_counting_channel(&channel_id) && ids.iter().any(|id| self.game.holds_count(id)) {
            self.count_message_gone(&ctx, "lost");
        }
    }
}

export_bot!(Counting);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn break_messages_name_the_number_and_the_reason() {
        let wrong = broken_text("A", 24, 25, &Why::Wrong { said: 27 });
        assert!(wrong.contains("broke the streak at **24**"));
        assert!(wrong.contains("was **25**, not 27"));
        assert!(wrong.ends_with("Start again from **1**."));
        assert!(broken_text("A", 3, 4, &Why::Twice).contains("twice in a row"));
        assert!(broken_text("A", 0, 1, &Why::Wrong { said: 9 }).contains("starts at **1**"));
    }

    #[test]
    fn status_reads_well_off_and_on() {
        let mut g = Game::default();
        assert!(status(&g).contains("Counting is off"));
        g.channel = Some("C".into());
        g.channel_name = Some("counting".into());
        g.play("a", "m", Some(1), 0);
        let s = status(&g);
        assert!(s.contains("#counting"));
        assert!(s.contains("the next number is **2**"));
        assert!(s.contains("Last counted by: <@a>"));
        assert!(s.contains("aren't just a number are deleted"));
        assert!(!s.contains("Milestones"));
        g.set_count(999);
        g.play("b", "m2", Some(1000), 1);
        assert!(status(&g).contains("Milestones: **1000** by <@b>\n"));
    }
}
