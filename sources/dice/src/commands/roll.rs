//! `/roll 2d6+1`: rolls the dice and shows each die and the total in the channel. With no dice
//! given, one six-sided die. Notation it can't read is explained only to whoever asked.

use zaun_bot::prelude::*;
use zaun_bot::types::OptionKind;

use super::{HostRandom, answer, refuse};
use crate::roll;

pub const NAME: &str = "roll";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(
        NAME,
        "Roll dice, like 2d6+1 (a six-sided die if you leave it empty)",
    )
    .option(
        CommandOptionBuilder::new(
            OptionKind::String,
            "dice",
            "Dice to roll, like d20, 2d6+1 or 3d8-2",
        )
        .length(1, 60),
    )
    .build()
}

pub fn run(ctx: &Context, command: &CommandData) {
    match roll::parse(command.str("dice").unwrap_or("")) {
        Ok(terms) => {
            let (total, work) = roll::roll(&terms, &mut HostRandom);
            answer(ctx, format!("🎲 {work} = **{total}**"));
        }
        Err(why) => refuse(ctx, &format!("I can't roll that: {why}.")),
    }
}
