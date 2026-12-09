//! How a poll looks in the channel: an embed with the question, the counts and who asked,
//! and while it is open, a button per option and a button to close it.

use zaun_bot::prelude::*;

use crate::components::{close, vote};
use crate::model::Poll;

/// Embed colours: green for open polls, a quiet grey once closed.
const OPEN_COLOR: u32 = 0x2f9e44;
const CLOSED_COLOR: u32 = 0x868e96;

/// The message for poll `id`. A closed poll shows the final result and no buttons.
pub fn poll(id: &str, poll: &Poll, closed: bool) -> Reply {
    let embed = EmbedBuilder::new()
        .title(format!("📊 {}", poll.question))
        .description(poll.lines(closed))
        .footer(poll.footer(closed))
        .color(if closed { CLOSED_COLOR } else { OPEN_COLOR });
    let mut reply = Reply::new().embed(embed);
    if closed {
        return reply;
    }
    // Five buttons a row, so ten options take two rows.
    for (row, chunk) in poll.options.chunks(5).enumerate() {
        let buttons = chunk
            .iter()
            .enumerate()
            .map(|(i, option)| Button::secondary(vote::custom_id(id, row * 5 + i), option.clone()));
        reply = reply.row(ActionRow::buttons(buttons));
    }
    reply.row(ActionRow::buttons([Button::danger(
        close::custom_id(id),
        "Close poll",
    )
    .emoji("🔒")]))
}
