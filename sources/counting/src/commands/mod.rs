//! The slash commands. Each file holds one command: its definition (`definition`) and what it
//! does (`run`). To add a command, add a file and list it in both functions below.

mod counting;
mod counting_admin;

use zaun_bot::prelude::*;

use crate::Counting;

/// Every command the bot offers; the host shows them in the command picker.
pub fn all() -> Vec<ApplicationCommand> {
    vec![counting::definition(), counting_admin::definition()]
}

/// Runs the command a member used.
pub fn run(bot: &mut Counting, ctx: &Context, command: &CommandData) {
    match command.name.as_str() {
        counting::NAME => counting::run(bot, ctx),
        counting_admin::NAME => counting_admin::run(bot, ctx, command),
        _ => {}
    }
}
