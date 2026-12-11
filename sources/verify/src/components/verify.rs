//! **Verify** on the panel (`v`): gives whoever pressed it their challenge, as the staff chose
//! it (the picture code for everyone during a raid).

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;

use crate::{Verify, verifying};

/// The button's `custom_id`.
pub const NAME: &str = "v";

pub fn run(bot: &mut Verify, ctx: &Context, click: &ComponentInteraction, _: Args<'_>) -> Result {
    verifying::start(bot, ctx, click, false)
}
