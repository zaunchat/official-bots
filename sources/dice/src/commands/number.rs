//! `/number min max`: a random whole number between the two, both included, said in the
//! channel. The two may be given in either order.

use zaun_bot::prelude::*;
use zaun_bot::types::OptionKind;

use super::{HostRandom, answer, refuse};
use crate::roll;

pub const NAME: &str = "number";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "A random whole number between two numbers")
        .option(
            CommandOptionBuilder::new(OptionKind::Integer, "min", "The smallest number").required(),
        )
        .option(
            CommandOptionBuilder::new(OptionKind::Integer, "max", "The largest number").required(),
        )
        .build()
}

pub fn run(ctx: &Context, command: &CommandData) {
    let (Some(min), Some(max)) = (command.int("min"), command.int("max")) else {
        return refuse(ctx, "Give both a smallest and a largest number.");
    };
    let n = roll::between(min, max, &mut HostRandom);
    answer(
        ctx,
        format!("🔢 **{n}** (between {} and {})", min.min(max), min.max(max)),
    );
}
