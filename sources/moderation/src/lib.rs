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
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state, the [`EventHandler`] impl, which only hands each
//!   event to its handler, and the [`Framework`] impl, whose router sends each command to its
//!   own.
//! - `commands/`: one file per slash command, holding its definition and what it does;
//!   `commands/mod.rs` builds the router.
//! - `events/`: one file per kind of event the bot reacts to.
//! - `members.rs`: the member a command acts on: who was picked, whether the moderator may act
//!   on them, and telling them by direct message.
//! - `modlog.rs`: the entries of the mod log, and posting them.
//! - `edit_entries.rs`: taking a deleted message's text back out of the mod log.
//! - `bans.rs`: the bans the bot remembers, for `/unban`'s suggestions.
//! - `duration.rs`, `rank.rs`, `settings.rs`: the rules, with no host calls, so they are tested
//!   natively (over the SDK's duration parser and role positions).
//! - `store.rs`: what the bot keeps in storage, and under which keys.
//! - `text.rs`: the bot's longer messages, and how it quotes text.

mod bans;
mod commands;
pub mod duration;
mod edit_entries;
mod events;
mod members;
mod modlog;
pub mod rank;
pub mod settings;
mod store;
mod text;

use std::collections::{HashMap, VecDeque};

use zaun_bot::framework::{App, Framework, Router};
use zaun_bot::prelude::*;
use zaun_bot::types::{Event, MemberBan, MemberTimeout, MemberUnban};

use settings::Settings;

/// The bot's state. The host keeps one instance per community.
#[derive(Default)]
pub(crate) struct Moderation {
    /// What the owner set up with `/mod-settings` (stored).
    pub settings: Settings,
    /// Whether the event being handled happened in a direct message (`before_event`): the
    /// bot moderates the community's channels, not its own DMs.
    pub in_dm: bool,
    /// message id -> (author, channel), newest last; memory only.
    pub authors: HashMap<String, (String, String)>,
    pub author_order: VecDeque<String>,
    /// Members the bot just timed out, and channels it just purged (ms), so the host's events
    /// about them are not logged twice.
    pub timed_out: HashMap<String, u64>,
    pub purged: HashMap<String, u64>,
}

impl Moderation {
    /// Whether `channel` is the mod-log channel; what happens there is not logged.
    pub fn logs_channel(&self, channel: &str) -> bool {
        self.settings.log_channel.as_deref() == Some(channel)
    }
}

impl EventHandler for Moderation {
    fn start(&mut self, _: &Context, _: &Config) -> Result {
        self.settings = store::load(store::SETTINGS).unwrap_or_default();
        Ok(())
    }

    /// Edits come without a DM flag of their own: it is read from the event here.
    fn before_event(&mut self, _: &Context, event: &Event) -> Result {
        self.in_dm = matches!(event, Event::MessageUpdated(m) if m.is_dm);
        Ok(())
    }

    fn message_create(&mut self, _: &Context, message: Message) -> Result {
        events::message_created::handle(self, &message);
        Ok(())
    }

    /// Direct messages to the bot are not moderated.
    fn direct_message(&mut self, _: &Context, _: Message) -> Result {
        Ok(())
    }

    fn message_update(
        &mut self,
        ctx: &Context,
        before: Option<String>,
        message: Message,
    ) -> Result {
        if !self.in_dm {
            events::message_edited::handle(self, ctx, before, &message);
        }
        Ok(())
    }

    fn message_delete(&mut self, ctx: &Context, channel_id: Id, message_id: Id) -> Result {
        events::message_deleted::handle(self, ctx, &channel_id, &message_id);
        Ok(())
    }

    fn message_delete_bulk(&mut self, _: &Context, channel_id: Id, ids: Vec<Id>) -> Result {
        events::message_deleted::handle_bulk(self, &channel_id, &ids);
        Ok(())
    }

    fn ban_add(&mut self, ctx: &Context, ban: MemberBan) -> Result {
        events::member_banned::handle(self, ctx, &ban);
        Ok(())
    }

    fn ban_remove(&mut self, ctx: &Context, unban: MemberUnban) -> Result {
        events::member_unbanned::handle(self, ctx, &unban);
        Ok(())
    }

    fn member_timeout(&mut self, _: &Context, timeout: MemberTimeout) -> Result {
        events::member_timed_out::handle(self, &timeout);
        Ok(())
    }
}

impl Framework for Moderation {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<Moderation>);

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::types::{Mentions, MessageUpdate};
    use zaun_bot::{Bot, testing};

    use super::*;

    fn bot_with_log() -> Moderation {
        let mut bot = Moderation::default();
        bot.settings.log_channel = Some("LOG".to_owned());
        bot.settings.log_edits = true;
        bot
    }

    fn me() -> Context {
        Context {
            me: Some(Ready {
                bot_id: "B".to_owned(),
                member_id: "BOT".to_owned(),
                community_id: "COM".to_owned(),
            }),
        }
    }

    fn edited(is_dm: bool) -> Event {
        let now = zaun_bot::time::now_ms();
        Event::MessageUpdated(MessageUpdate {
            message: Message {
                message_id: "M".to_owned(),
                channel_id: "C".to_owned(),
                sequence: 1,
                author_id: "A".to_owned(),
                created_at: now,
                edited_at: Some(now),
                content: "after".to_owned(),
                embeds: vec![],
                components: vec![],
                flags: 0,
                reply_to: None,
                mentions: Mentions {
                    everyone: false,
                    members: vec![],
                    roles: vec![],
                },
                attachments: vec![],
                interaction: None,
            },
            is_dm,
            before: Some("before".to_owned()),
        })
    }

    fn sends(calls: &[testing::Call]) -> usize {
        calls.iter().filter(|c| c.name == "messages.send").count()
    }

    /// An edit in a channel is logged; one in a direct message with the bot is not (the DM flag
    /// is read in `before_event`, as `message_update` no longer carries it).
    #[test]
    fn edits_in_direct_messages_are_not_logged() {
        testing::reset();
        let mut bot = bot_with_log();
        Bot::on_event(&mut bot, me(), edited(true));
        assert_eq!(sends(&testing::calls()), 0);
        Bot::on_event(&mut bot, me(), edited(false));
        let calls = testing::calls();
        assert_eq!(sends(&calls), 1);
        let send = calls.iter().find(|c| c.name == "messages.send").unwrap();
        assert_eq!(send.args[0], "\"LOG\"");
        assert!(send.args[1].contains("Message edited"));
    }

    /// A ban or unban the bot made itself is not logged again; anyone else's is.
    #[test]
    fn only_others_bans_are_logged() {
        testing::reset();
        let bot = bot_with_log();
        let ban = |by: &str| MemberBan {
            member_id: "X".to_owned(),
            by: Some(by.to_owned()),
            reason: None,
        };
        events::member_banned::handle(&bot, &me(), &ban("BOT"));
        assert!(testing::calls().is_empty());
        events::member_banned::handle(&bot, &me(), &ban("MOD"));
        assert_eq!(sends(&testing::calls()), 1);
        let unban = |by: &str| MemberUnban {
            member_id: "X".to_owned(),
            by: Some(by.to_owned()),
            reason: None,
        };
        events::member_unbanned::handle(&bot, &me(), &unban("BOT"));
        assert_eq!(sends(&testing::calls()), 0);
        events::member_unbanned::handle(&bot, &me(), &unban("MOD"));
        assert_eq!(sends(&testing::calls()), 1);
    }
}
