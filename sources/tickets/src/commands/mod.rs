//! The slash commands. Each file holds one command: its definition (`definition`) and what it
//! does (`run`). To add a command, add a file and list it in the functions below.

mod ticket;
mod tickets;

use zaun_bot::prelude::*;

use crate::Tickets;

/// Every command the bot offers; the host shows them in the command picker.
pub fn all() -> Vec<ApplicationCommand> {
    vec![tickets::definition(), ticket::definition()]
}

/// Runs the command a member used.
pub fn run(bot: &mut Tickets, ctx: &Context, command: &CommandData) {
    match command.name.as_str() {
        tickets::NAME => tickets::run(bot, ctx, command),
        ticket::NAME => ticket::run(bot, ctx, command),
        _ => {}
    }
}

/// Suggestions while a member types an option: the kinds of tickets.
pub fn autocomplete(bot: &Tickets, _ctx: &Context, command: &CommandData) -> Vec<Choice> {
    match command.name.as_str() {
        tickets::NAME => tickets::autocomplete(bot),
        _ => ticket::autocomplete(bot),
    }
}
