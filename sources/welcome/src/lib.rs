//! Welcome: greets each new member in a channel the owner picks, and optionally by direct
//! message. Set up with `/welcome` (members who can manage the community only): pick the
//! channel, write the message (`{member}` mentions them, `{name}` is their name), add a direct
//! message, preview it, or turn welcomes off. Bots are never welcomed.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state and the [`Bot`] impl, which only hands each call to
//!   a command or an event handler.
//! - `commands/`: one file per slash command, holding its definition and what it does.
//! - `events/`: one file per kind of event the bot reacts to.
//! - `settings.rs`: what the owner set up and how a welcome is filled in, with no host calls,
//!   so it is tested natively.
//! - `store.rs`: what the bot keeps in storage.

mod commands;
mod events;
pub mod settings;
mod store;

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
    pub fn channel_welcome(&self, member_id: &str, name: &str) -> Reply {
        let (text, mentions) =
            settings::fill(self.settings.message(), &mention::member(member_id), name);
        let reply = Reply::new().content(text);
        if mentions {
            reply.mention_member(member_id.to_owned())
        } else {
            reply
        }
    }
}

impl Bot for Welcome {
    fn on_start(&mut self, _: &Config) {
        self.settings = store::load();
    }

    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        commands::all()
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        commands::run(self, &ctx, &command);
    }

    fn on_member_join(&mut self, ctx: EventContext, member: Member) {
        events::member_joined::handle(self, &ctx, &member);
    }
}

export_bot!(Welcome);
