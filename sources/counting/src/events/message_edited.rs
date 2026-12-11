//! A message in the counting channel was edited. If it held the count and no longer says it,
//! a notice says so (the count stands). A number edited into words is deleted, like any words.

use zaun_bot::prelude::*;

use super::{message_deleted, remove};
use crate::Counting;
use crate::game::{STALE_MS, parse_number};
use zaun_bot::time::now_ms;

pub fn handle(bot: &mut Counting, ctx: &Context, message: &Message) {
    if bot.game.channel.as_deref() != Some(&message.channel_id) || ctx.is_me(&message.author_id) {
        return;
    }
    // An edit the host hands over late or again changes nothing.
    let edited = message.edited_at.unwrap_or(message.created_at);
    if now_ms().saturating_sub(edited) > STALE_MS {
        return;
    }
    let number = parse_number(&message.content);
    if bot.game.holds_count(&message.message_id) && number != Some(bot.game.count) {
        message_deleted::count_message_gone(bot, "edited");
    }
    // Bots' messages (the bot's own notices among them) are never deleted.
    if number.is_none()
        && !message.content.trim().is_empty()
        && message.interaction.is_none()
        && !super::message_created::is_bot(bot, ctx, &message.author_id)
    {
        remove(bot, message);
    }
}
