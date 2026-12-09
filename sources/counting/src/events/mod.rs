//! What the bot does when something happens. Each file handles one kind of event; `lib.rs`
//! hands the event over.

pub mod message_created;
pub mod message_deleted;
pub mod message_edited;
pub mod timer;

use zaun_bot::prelude::*;

/// Deletes a message that doesn't belong in the counting channel. The host refuses when the
/// author ranks above the bot (the owner, for one); the message then stays.
pub fn remove(message: &Message) {
    if let Err(e) = message.delete() {
        log_info!(
            "could not delete a message in the counting channel: {}",
            e.code
        );
    }
}
