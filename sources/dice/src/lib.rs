//! Dice: `/roll`, `/flip`, `/choose` and `/number`. Needs no permission beyond answering the
//! command it is given, and stores nothing.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot and the [`Bot`] impl, which only hands each command to its
//!   file.
//! - `commands/`: one file per slash command, holding its definition and what it does.
//! - `roll.rs`: dice notation, picks and ranges, with no host calls, so they are tested
//!   natively.

mod commands;
pub mod roll;

use zaun_bot::prelude::*;

/// The bot. It keeps nothing between commands, so it has no state.
#[derive(Default)]
pub(crate) struct Dice;

impl Bot for Dice {
    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        commands::all()
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        commands::run(&ctx, &command);
    }
}

export_bot!(Dice);
