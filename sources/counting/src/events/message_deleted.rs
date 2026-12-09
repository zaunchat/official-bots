//! Messages in the counting channel were deleted. If one held the count, a notice says so:
//! the count stands, and the next number is still one more.

use zaun_bot::prelude::*;

use crate::{Counting, text};

pub fn handle(bot: &mut Counting, channel_id: &str, message_ids: &[String]) {
    if bot.game.channel.as_deref() == Some(channel_id)
        && message_ids.iter().any(|id| bot.game.holds_count(id))
    {
        count_message_gone(bot, "deleted");
    }
}

/// Posts the "their number went away" notice, once per message.
pub fn count_message_gone(bot: &mut Counting, verb: &str) {
    let Some(channel) = bot.game.channel.clone() else {
        return;
    };
    let notice = text::count_message_gone(&bot.game, verb);
    // Said once per message: a later edit of the same message changes nothing.
    bot.game.last_message = None;
    let _ = bot.save();
    if let Err(e) = bot.notices.post(&channel, notice) {
        log_info!("no notice in the counting channel: {}", e.code);
    }
}
