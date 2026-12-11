//! Welcome: greets each new member in a channel the owner picks, and optionally by direct
//! message. Set up with `/welcome` (members who can manage the community only): pick the
//! channel, write the message (`{member}` mentions them, `{name}` is their name), add a direct
//! message, preview it, or turn welcomes off. Bots are never welcomed.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state, the [`EventHandler`] impl, which only hands each
//!   event to its handler, and the [`Framework`] impl, which routes the commands
//!   (`zaun_bot::framework`).
//! - `commands/`: one file per slash command, holding its definition and its handlers.
//! - `events/`: one file per kind of event the bot reacts to.
//! - `settings.rs`: what the owner set up and how a welcome is filled in, with no host calls,
//!   so it is tested natively.
//! - `store.rs`: what the bot keeps in storage.

mod commands;
mod events;
pub mod settings;
mod store;

use zaun_bot::framework::{App, Framework, Router};
use zaun_bot::prelude::*;

use settings::Settings;

/// The bot's state. The host keeps one instance per community.
#[derive(Default)]
pub(crate) struct Welcome {
    /// What the owner set up (stored).
    pub settings: Settings,
}

impl Welcome {
    /// Stores `settings` and, once they are stored, uses them.
    ///
    /// # Errors
    /// Why storage refused them, for the log.
    pub fn save(&mut self, settings: Settings) -> Result<(), String> {
        store::save(&settings)?;
        self.settings = settings;
        Ok(())
    }

    /// The channel welcome for a member, filled in. It notifies them when the message
    /// mentions them.
    pub fn channel_welcome(&self, member_id: &str, name: &str) -> CreateMessage {
        let (text, mentions) =
            settings::fill(self.settings.message(), &mention::member(member_id), name);
        let reply = CreateMessage::new().content(text);
        if mentions {
            reply.mention_member(member_id.to_owned())
        } else {
            reply
        }
    }
}

impl EventHandler for Welcome {
    fn start(&mut self, _: &Context, _: &Config) -> Result {
        self.settings = store::load();
        Ok(())
    }

    fn member_add(&mut self, ctx: &Context, member: Member) -> Result {
        events::member_joined::handle(self, ctx, &member);
        Ok(())
    }
}

impl Framework for Welcome {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<Welcome>);
