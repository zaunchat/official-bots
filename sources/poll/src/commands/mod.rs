//! The slash commands. Each file holds one command: its definition (`definition`) and what it
//! does (`run`). To add a command, add a file and list it in both functions below.

mod poll;

use zaun_bot::prelude::*;

/// Every command the bot offers; the host shows them in the command picker.
pub fn all() -> Vec<ApplicationCommand> {
    vec![poll::definition()]
}

/// Runs the command a member used.
pub fn run(ctx: &Context, command: &CommandData) {
    if command.name == poll::NAME {
        poll::run(ctx, command);
    }
}
