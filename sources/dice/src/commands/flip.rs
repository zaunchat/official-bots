//! `/flip`: flips a coin and says Heads or Tails in the channel.

use zaun_bot::prelude::*;

use super::{HostRandom, answer};
use crate::roll::Random;

pub const NAME: &str = "flip";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Flip a coin").build()
}

pub fn run(ctx: &Context) {
    let side = if HostRandom.below(2) == 0 {
        "Heads"
    } else {
        "Tails"
    };
    answer(ctx, format!("🪙 **{side}**"));
}
