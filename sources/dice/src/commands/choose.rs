//! `/choose pizza, tacos, soup`: picks one of the choices and says it in the channel. Fewer
//! than two choices, or more than 100, is explained only to whoever asked.

use zaun_bot::prelude::*;
use zaun_bot::types::OptionKind;

use super::{HostRandom, answer, refuse};
use crate::roll::{self, Random};

pub const NAME: &str = "choose";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Pick one from a list")
        .option(
            CommandOptionBuilder::new(
                OptionKind::String,
                "options",
                "Choices separated by commas, like pizza, tacos, soup",
            )
            .required()
            .length(1, 1000),
        )
        .build()
}

pub fn run(ctx: &Context, command: &CommandData) {
    let items = roll::split_list(command.str("options").unwrap_or(""));
    match items.len() {
        0 => refuse(
            ctx,
            "Give me something to choose from, like: pizza, tacos, soup.",
        ),
        1 => refuse(ctx, "Give me at least two choices, separated by commas."),
        n if n > 100 => refuse(ctx, "That's more than 100 choices. Try fewer."),
        n => {
            let pick = &items[HostRandom.below(n as u64) as usize];
            answer(ctx, format!("👉 **{pick}** (from {n} choices)"));
        }
    }
}
