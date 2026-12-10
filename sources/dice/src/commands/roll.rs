//! `/roll 2d6+1`: rolls the dice and shows each die and the total in the channel. With no dice
//! given, one six-sided die. Notation it can't read is explained only to whoever asked.

use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use super::answer;
use crate::{Dice, roll};

pub const NAME: &str = "roll";

pub fn definition() -> SlashCommand {
    SlashCommand::new(
        NAME,
        "Roll dice, like 2d6+1 (a six-sided die if you leave it empty)",
    )
    .option(
        CommandOptionBuilder::string("dice", "Dice to roll, like d20, 2d6+1 or 3d8-2")
            .length(1, 60),
    )
}

pub fn run(_: &mut Dice, ctx: &Context, command: &CommandData) -> HandlerResult {
    let terms = roll::parse(command.str("dice").unwrap_or(""))
        .map_err(|why| format!("I can't roll that: {why}."))?;
    let (total, work) = roll::roll(&terms, &mut Rng::new());
    answer(ctx, format!("🎲 {work} = **{total}**"));
    Ok(())
}
