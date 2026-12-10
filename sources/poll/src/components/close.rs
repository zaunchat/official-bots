//! "Close poll" (`c:<poll>`): the person who asked closes the poll. The message shows the
//! final result without buttons, and the poll's data is deleted. Anyone else is told, only to
//! them, that they can't.

use zaun_bot::custom_id::Args;
use zaun_bot::framework::{HandlerResult, ensure};
use zaun_bot::prelude::*;

use crate::{PollBot, render, store};

/// The button's route: its `custom_id` is `c:<poll>`.
pub const NAME: &str = "c";

/// The `custom_id` of the close button of poll `poll_id`.
pub fn custom_id(poll_id: &str) -> String {
    format!("{NAME}:{poll_id}")
}

/// `args` is the `custom_id` after `c:`, the poll's id.
pub fn run(_: &mut PollBot, ctx: &Context, _: &ComponentData, mut args: Args) -> HandlerResult {
    let Some(poll_id) = args.rest() else {
        return Ok(());
    };
    let poll = store::load(poll_id).ok_or("This poll is already closed.")?;
    ensure(
        poll.author == ctx.member.member_id,
        "Only the person who asked can close this poll.",
    )?;
    store::delete(poll_id);
    let _ = ctx.update_message(render::poll(poll_id, &poll, true));
    Ok(())
}
