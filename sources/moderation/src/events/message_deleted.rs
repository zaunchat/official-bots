//! Messages were deleted, one or many at once. Any edit entry quoting them loses its text, and
//! the mod log records the deletion (when the owner keeps "log deletes" on): who wrote the
//! message and where, never the text.
//!
//! Not logged: deletions in the mod-log channel, the bot's own messages, and the bulk delete
//! of the bot's own `/purge` (it wrote its entry already).

use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;

use super::OWN_ACTION_MS;
use crate::modlog::{self, GRAY, entry};
use crate::{Moderation, edit_entries};

/// One message was deleted.
pub fn handle(bot: &mut Moderation, ctx: &EventContext, channel_id: &str, message_id: &str) {
    edit_entries::take_back(message_id);
    let author = bot.authors.remove(message_id).map(|(a, _)| a);
    if !bot.settings.log_deletes
        || bot.logs_channel(channel_id)
        || author.as_deref().is_some_and(|a| ctx.is_me(a))
    {
        return;
    }
    let who = author.as_deref().map_or(
        "*(not known: sent before I started)*".to_owned(),
        mention::member,
    );
    modlog::post(
        bot,
        entry(
            "Message deleted",
            GRAY,
            &[("Author", who), ("Channel", mention::channel(channel_id))],
        ),
    );
}

/// Many messages were deleted at once (a purge, or a ban that deletes messages).
pub fn handle_bulk(bot: &mut Moderation, channel_id: &str, ids: &[String]) {
    for id in ids {
        edit_entries::take_back(id);
        bot.authors.remove(id);
    }
    let ours = bot
        .purged
        .get(channel_id)
        .is_some_and(|&at| now_ms().saturating_sub(at) < OWN_ACTION_MS);
    if ours || !bot.settings.log_deletes || bot.logs_channel(channel_id) {
        return;
    }
    modlog::post(
        bot,
        entry(
            &format!("{} messages deleted", ids.len()),
            GRAY,
            &[("Channel", mention::channel(channel_id))],
        ),
    );
}
