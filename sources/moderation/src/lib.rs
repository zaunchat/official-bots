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
//! - `lib.rs` (this file): the bot's state and the [`Bot`] impl, which only hands each call to
//!   a command or an event handler.
//! - `commands/`: one file per slash command, holding its definition and what it does.
//! - `events/`: one file per kind of event the bot reacts to.
//! - `members.rs`: the member a command acts on: who was picked, whether the moderator may act
//!   on them, and telling them by direct message.
//! - `modlog.rs`: the entries of the mod log, and posting them.
//! - `edit_entries.rs`: taking a deleted message's text back out of the mod log.
//! - `bans.rs`: the bans the bot remembers, for `/unban`'s suggestions.
//! - `duration.rs`, `rank.rs`, `settings.rs`: the rules, with no host calls, so they are tested
//!   natively.
//! - `store.rs`: what the bot keeps in storage, and under which keys.
//! - `text.rs`: the bot's longer messages, and how it cuts and quotes text.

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
use std::time::{SystemTime, UNIX_EPOCH};

use zaun_bot::prelude::*;
use zaun_bot::types::{MemberBan, MemberTimeout, MemberUnban};

use settings::Settings;

/// The bot's state. The host keeps one instance per community.
#[derive(Default)]
pub(crate) struct Moderation {
    /// What the owner set up with `/mod-settings` (stored).
    pub settings: Settings,
    /// The bot's own member id.
    pub me: Option<String>,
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

/// The time now, in ms since 1970.
pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl Bot for Moderation {
    fn on_start(&mut self, _: &Config) {
        self.settings = store::load(store::SETTINGS).unwrap_or_default();
    }

    fn on_ready(&mut self, _: EventContext, me: Ready) {
        self.me = Some(me.member_id);
    }

    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        commands::all()
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        commands::run(self, &ctx, &command);
    }

    fn on_autocomplete(&mut self, _: Context, command: CommandData) -> Vec<Choice> {
        commands::autocomplete(&command)
    }

    fn on_message_create(&mut self, _: EventContext, message: Message, is_dm: bool) {
        if !is_dm {
            events::message_created::handle(self, &message);
        }
    }

    fn on_message_update(
        &mut self,
        ctx: EventContext,
        before: Option<String>,
        message: Message,
        is_dm: bool,
    ) {
        if !is_dm {
            events::message_edited::handle(self, &ctx, before, &message);
        }
    }

    fn on_message_delete(&mut self, ctx: EventContext, channel_id: String, message_id: String) {
        events::message_deleted::handle(self, &ctx, &channel_id, &message_id);
    }

    fn on_message_delete_bulk(&mut self, _: EventContext, channel_id: String, ids: Vec<String>) {
        events::message_deleted::handle_bulk(self, &channel_id, &ids);
    }

    fn on_member_ban(&mut self, _: EventContext, ban: MemberBan) {
        events::member_banned::handle(self, &ban);
    }

    fn on_member_unban(&mut self, _: EventContext, unban: MemberUnban) {
        events::member_unbanned::handle(self, &unban);
    }

    fn on_member_timeout(&mut self, _: EventContext, timeout: MemberTimeout) {
        events::member_timed_out::handle(self, &timeout);
    }
}

export_bot!(Moderation);
