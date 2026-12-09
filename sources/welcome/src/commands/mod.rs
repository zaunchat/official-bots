//! The slash commands. Each file holds one command: its definition (`definition`) and what it
//! does (`run`). To add a command, add a file and list it in both functions below.

mod welcome;

use zaun_bot::prelude::*;

use crate::Welcome;

/// Every command the bot offers; the host shows them in the command picker.
pub fn all() -> Vec<ApplicationCommand> {
    vec![welcome::definition()]
}

/// Runs the command a member used.
pub fn run(bot: &mut Welcome, ctx: &Context, command: &CommandData) {
    if command.name == welcome::NAME {
        welcome::run(bot, ctx, command);
    }
}
