//! "Close poll" (`c:<poll>`): the person who asked closes the poll. The message shows the
//! final result without buttons, and the poll's data is deleted. Anyone else is told, only to
//! them, that they can't.

use zaun_bot::prelude::*;

use crate::{render, store};

/// What the button's `custom_id` starts with.
pub const PREFIX: &str = "c:";

/// The `custom_id` of the close button of poll `poll_id`.
pub fn custom_id(poll_id: &str) -> String {
    format!("{PREFIX}{poll_id}")
}

/// `poll_id` is the `custom_id` after [`PREFIX`].
pub fn run(ctx: &Context, poll_id: &str) {
    let Some(poll) = store::load(poll_id) else {
        let _ = ctx.reply_ephemeral("This poll is already closed.");
        return;
    };
    if poll.author != ctx.member.member_id {
        let _ = ctx.reply_ephemeral("Only the person who asked can close this poll.");
        return;
    }
    store::delete(poll_id);
    let _ = ctx.update_message(render::poll(poll_id, &poll, true));
}
