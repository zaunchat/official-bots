//! **Another kind of challenge** (`a`), on the panel and under each picture: a challenge without
//! a picture, for members who use a screen reader or can't read the code. It is the staff's
//! question when they set one, else picking the named picture, and it stays available during
//! a raid.

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;

use crate::{Verify, verifying};

/// The button's `custom_id`.
pub const NAME: &str = "a";

pub fn run(bot: &mut Verify, ctx: &Context, click: &ComponentInteraction, _: Args<'_>) -> Result {
    verifying::start(bot, ctx, click, true)
}
