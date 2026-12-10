//! What the bot does when something happens. Each file handles one kind of event; `lib.rs`
//! hands the event over.

pub mod message_created;
pub mod message_deleted;
pub mod message_edited;
pub mod timer;

use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;

use crate::Counting;

/// Deletes a message that doesn't belong in the counting channel. The host refuses when the
/// author ranks above the bot (the owner, for one); the message then stays. Past
/// [`crate::game::DELETES_PER_MINUTE`] in a minute nothing more is deleted until it passes.
pub fn remove(bot: &mut Counting, message: &Message) {
    if !bot.deletes.take(now_ms()) {
        log_info!("too many deletions this minute: a message in the counting channel stays");
        return;
    }
    if let Err(e) = message.delete() {
        log_info!(
            "could not delete a message in the counting channel: {}",
            e.code
        );
    }
}
