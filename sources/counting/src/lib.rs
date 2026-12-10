//! Counting: members count up one number at a time in a channel moderators pick, alone or
//! together. Only correct numbers stay in the channel: wrong numbers, duplicates and anything
//! that isn't a number are deleted, and the count goes on; what the bot says there is deleted
//! again after a few seconds. Only a moderator resets the count.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state, the [`Bot`] impl, which only hands each event to its
//!   handler, and the [`Framework`] impl, which routes the commands (`zaun_bot::framework`).
//! - `commands/`: one file per slash command, holding its definition and its handlers.
//! - `events/`: one file per kind of event the bot reacts to.
//! - `game.rs`: the counting rules, with no host calls, so they are tested natively.
//! - `notices.rs`: the bot's notices, deleted again after a few seconds.
//! - `store.rs`: what the bot keeps in storage.
//! - `text.rs`: the bot's longer messages.

mod commands;
mod events;
pub mod game;
mod notices;
mod store;
mod text;

use std::collections::HashMap;

use zaun_bot::framework::{App, Framework, Router};
use zaun_bot::prelude::*;

use game::Game;
use notices::Notices;

/// The bot's state. The host keeps one instance per community.
#[derive(Default)]
pub(crate) struct Counting {
    /// The count, the best and the counting channel (stored).
    pub game: Game,
    /// The bot's notices waiting to be deleted (stored).
    pub notices: Notices,
    /// Members known to be bots (true) or people (false); bots never count.
    pub bots: HashMap<String, bool>,
    /// The deletions of the last minute: past [`game::DELETES_PER_MINUTE`], messages stay.
    pub deletes: game::DeleteBudget,
}

impl Counting {
    /// Saves the game; called after every change to it. An error is the host's code.
    pub fn save(&self) -> Result<(), String> {
        store::save(store::GAME, &self.game)
    }
}

impl Bot for Counting {
    fn on_start(&mut self, _: &Config) {
        self.game = store::load(store::GAME);
        self.notices = Notices::load();
    }

    fn on_message_create(&mut self, ctx: EventContext, message: Message, is_dm: bool) {
        if !is_dm {
            events::message_created::handle(self, &ctx, &message);
        }
    }

    fn on_message_update(
        &mut self,
        ctx: EventContext,
        _before: Option<String>,
        message: Message,
        _is_dm: bool,
    ) {
        events::message_edited::handle(self, &ctx, &message);
    }

    fn on_message_delete(&mut self, _: EventContext, channel_id: String, message_id: String) {
        events::message_deleted::handle(self, &channel_id, &[message_id]);
    }

    fn on_message_delete_bulk(&mut self, _: EventContext, channel_id: String, ids: Vec<String>) {
        events::message_deleted::handle(self, &channel_id, &ids);
    }

    fn on_timer(&mut self, _id: u64, tag: String) {
        events::timer::handle(self, &tag);
    }
}

impl Framework for Counting {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<Counting>);
