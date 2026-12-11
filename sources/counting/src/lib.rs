//! Counting: members count up one number at a time in a channel moderators pick, alone or
//! together. Only correct numbers stay in the channel: wrong numbers, duplicates and anything
//! that isn't a number are deleted, and the count goes on; what the bot says there is deleted
//! again after a few seconds. Only a moderator resets the count.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state, the [`EventHandler`] impl, which only hands each
//!   event to its handler, and the [`Framework`] impl, which routes the commands
//!   (`zaun_bot::framework`).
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

impl EventHandler for Counting {
    fn start(&mut self, _: &Context, _: &Config) -> Result {
        self.game = store::load(store::GAME);
        self.notices = Notices::load();
        Ok(())
    }

    fn message_create(&mut self, ctx: &Context, message: Message) -> Result {
        events::message_created::handle(self, ctx, &message);
        Ok(())
    }

    /// Direct messages are not counted.
    fn direct_message(&mut self, _: &Context, _: Message) -> Result {
        Ok(())
    }

    fn message_update(
        &mut self,
        ctx: &Context,
        _before: Option<String>,
        message: Message,
    ) -> Result {
        events::message_edited::handle(self, ctx, &message);
        Ok(())
    }

    fn message_delete(&mut self, _: &Context, channel_id: Id, message_id: Id) -> Result {
        events::message_deleted::handle(self, &channel_id, &[message_id]);
        Ok(())
    }

    fn message_delete_bulk(&mut self, _: &Context, channel_id: Id, ids: Vec<Id>) -> Result {
        events::message_deleted::handle(self, &channel_id, &ids);
        Ok(())
    }

    fn timer(&mut self, _: &Context, _id: u64, tag: String) -> Result {
        events::timer::handle(self, &tag);
        Ok(())
    }
}

impl Framework for Counting {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<Counting>);
