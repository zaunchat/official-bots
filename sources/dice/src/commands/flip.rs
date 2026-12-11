//! `/flip`: flips a coin and says Heads or Tails in the channel.

use zaun_bot::prelude::*;

use super::answer;
use crate::Dice;

pub const NAME: &str = "flip";

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Flip a coin")
}

pub fn run(_: &mut Dice, _: &Context, command: &CommandInteraction) -> Result {
    let side = if Rng::new().below(2) == 0 {
        "Heads"
    } else {
        "Tails"
    };
    answer(command, format!("🪙 **{side}**"));
    Ok(())
}
