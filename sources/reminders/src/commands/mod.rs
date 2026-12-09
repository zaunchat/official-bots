//! The slash commands. Each file holds one command: its definition (`definition`) and what it
//! does (`run`). To add a command, add a file and list it in both functions below.

mod remind;
pub mod reminders;

use zaun_bot::prelude::*;

use crate::Reminders;

/// Every command the bot offers; the host shows them in the command picker.
pub fn all() -> Vec<ApplicationCommand> {
    vec![remind::definition(), reminders::definition()]
}

/// Runs the command a member used.
pub fn run(bot: &mut Reminders, ctx: &Context, command: &CommandData) {
    match command.name.as_str() {
        remind::NAME => remind::run(bot, ctx, command),
        reminders::NAME => reminders::run(ctx),
        _ => {}
    }
}
