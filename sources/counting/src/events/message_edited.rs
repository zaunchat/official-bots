//! A message in the counting channel was edited. If it held the count and no longer says it,
//! a notice says so (the count stands). A number edited into words is deleted, like any words.

use zaun_bot::prelude::*;

use super::{message_deleted, remove};
use crate::Counting;
use crate::game::parse_number;

pub fn handle(bot: &mut Counting, ctx: &EventContext, message: &Message) {
    if bot.game.channel.as_deref() != Some(&message.channel_id) || ctx.is_me(&message.author_id) {
        return;
    }
    let number = parse_number(&message.content);
    if bot.game.holds_count(&message.message_id) && number != Some(bot.game.count) {
        message_deleted::count_message_gone(bot, "edited");
    }
    if number.is_none() && !message.content.trim().is_empty() {
        remove(message);
    }
}
