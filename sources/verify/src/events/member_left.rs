//! A member left (or was kicked or banned): their challenge (and its picture), tries and kick
//! are forgotten.

use zaun_bot::prelude::*;

use crate::{Verify, verifying};

pub fn handle(bot: &mut Verify, ctx: &Context, member_id: &str) {
    verifying::finish(bot, ctx, member_id);
}
