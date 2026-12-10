//! A message was edited: the mod log quotes its text before and after (when the owner keeps
//! "log edits" on). The bot remembers the entry, so it can take the text back out if the
//! message is deleted later.
//!
//! The text before comes only with `message_content`; without it, edits are not logged.
//! Edits in the mod-log channel and the bot's own are not logged either, nor an edit the host
//! hands over late or again (zaun-host 0.9.0 replayed old events on restart).

use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;

use crate::Moderation;
use crate::edit_entries::{self, EditEntry};
use crate::modlog::{self, BLUE, entry};
use crate::text::quote;

pub fn handle(bot: &Moderation, ctx: &EventContext, before: Option<String>, message: &Message) {
    if !bot.settings.log_edits
        || bot.logs_channel(&message.channel_id)
        || ctx.is_me(&message.author_id)
        || !super::fresh(message.edited_at.unwrap_or(message.created_at), now_ms())
    {
        return;
    }
    // The text before is there only when the bot may read the message whole.
    let Some(before) = before else { return };
    if before == message.content {
        return; // a link preview or an embed changed, not the text
    }
    let logged = modlog::post(
        bot,
        entry(
            "Message edited",
            BLUE,
            &[
                ("Member", mention::member(&message.author_id)),
                ("Channel", mention::channel(&message.channel_id)),
                ("Before", format!("\n{}", quote(&before))),
                ("After", format!("\n{}", quote(&message.content))),
            ],
        ),
    );
    if let Some((log_channel, log_message)) = logged {
        edit_entries::keep(
            &message.message_id,
            EditEntry {
                log_channel,
                log_message,
                author: message.author_id.clone(),
                channel: message.channel_id.clone(),
            },
        );
    }
}
