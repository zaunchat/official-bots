//! How a poll looks in the channel: an embed with the question, the counts and who asked,
//! and while it is open, a button per option and a button to close it.

use zaun_bot::prelude::*;
use zaun_bot::text::color;

use crate::components::{close, vote};
use crate::model::Poll;

/// The message for poll `id`. A closed poll shows the final result and no buttons.
pub fn poll(id: &str, poll: &Poll, closed: bool) -> CreateMessage {
    let embed = CreateEmbed::new()
        .title(format!("📊 {}", poll.question))
        .description(poll.lines(closed))
        .footer(poll.footer(closed))
        // Green for open polls, a quiet grey once closed.
        .color(if closed { color::GRAY } else { color::GREEN });
    let mut reply = CreateMessage::new().embed(embed);
    if closed {
        return reply;
    }
    // Five buttons a row, so ten options take two rows.
    for (row, chunk) in poll.options.chunks(5).enumerate() {
        let buttons = chunk.iter().enumerate().map(|(i, option)| {
            CreateButton::secondary(vote::custom_id(id, row * 5 + i), option.clone())
        });
        reply = reply.row(CreateActionRow::buttons(buttons));
    }
    reply.row(CreateActionRow::buttons([CreateButton::danger(
        close::custom_id(id),
        "Close poll",
    )
    .emoji("🔒")]))
}
