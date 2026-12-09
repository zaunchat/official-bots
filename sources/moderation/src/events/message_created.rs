//! A message was posted: the bot remembers who wrote it (in memory only, never the text), so
//! the mod log can say whose message was deleted.

use zaun_bot::prelude::*;

use crate::Moderation;

/// Messages whose author the bot remembers; past this, the oldest are forgotten.
const AUTHORS_KEPT: usize = 5000;

pub fn handle(bot: &mut Moderation, message: &Message) {
    if bot.authors.len() >= AUTHORS_KEPT
        && let Some(old) = bot.author_order.pop_front()
    {
        bot.authors.remove(&old);
    }
    bot.authors.insert(
        message.message_id.clone(),
        (message.author_id.clone(), message.channel_id.clone()),
    );
    bot.author_order.push_back(message.message_id.clone());
}
