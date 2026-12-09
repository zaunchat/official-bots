//! Poll: `/poll` posts a question with up to ten options as buttons. Each member has one vote,
//! which it can move or take back; counts update in place. The person who asked closes it,
//! which shows the final result. Open polls are kept in the bot's storage, so they survive
//! restarts and updates; a closed poll's data is deleted.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot and the [`Bot`] impl, which only hands each call to a
//!   command or a component handler.
//! - `commands/`: one file per slash command, holding its definition and what it does.
//! - `components/`: one file per kind of button (vote, close), named by its `custom_id`.
//! - `model.rs`: a poll and its votes, with no host calls, so it is tested natively.
//! - `render.rs`: how a poll looks in the channel: its embed and buttons.
//! - `store.rs`: what the bot keeps in storage.

mod commands;
mod components;
pub mod model;
mod render;
mod store;

use zaun_bot::prelude::*;

/// The bot. Everything it knows about a poll is in storage, so it has no state.
#[derive(Default)]
pub(crate) struct PollBot;

impl Bot for PollBot {
    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        commands::all()
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        commands::run(&ctx, &command);
    }

    fn on_component(&mut self, ctx: Context, component: ComponentData) {
        components::run(&ctx, &component);
    }
}

export_bot!(PollBot);
