//! The slash commands. Each command is a file or a folder holding its definition
//! (`definition`) and what it does (`run`). To add a command, add it and list it in the
//! functions below.

mod giveaway;

use zaun_bot::prelude::*;

use crate::Giveaways;

/// Every command the bot offers; the host shows them in the command picker.
pub fn all() -> Vec<ApplicationCommand> {
    vec![giveaway::definition()]
}

/// Runs the command a member used.
pub fn run(bot: &mut Giveaways, ctx: &Context, command: &CommandData) {
    if command.name == giveaway::NAME {
        giveaway::run(bot, ctx, command);
    }
}

/// Suggestions while a member types an option. Only `/giveaway`'s `id` asks for them.
pub fn autocomplete(command: &CommandData) -> Vec<Choice> {
    if command.name == giveaway::NAME {
        giveaway::autocomplete(command)
    } else {
        Vec::new()
    }
}
