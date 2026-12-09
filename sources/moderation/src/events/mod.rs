//! What the bot does when something happens. Each file handles one kind of event; `lib.rs`
//! hands the event over. Most of them write to the mod log.

pub mod member_banned;
pub mod member_timed_out;
pub mod member_unbanned;
pub mod message_created;
pub mod message_deleted;
pub mod message_edited;

use zaun_bot::prelude::*;

/// How long the bot's own actions (a timeout, a purge) keep it from logging the host's event
/// about them, in ms: the command already wrote its entry.
pub const OWN_ACTION_MS: u64 = 15_000;

/// Who did it, for the "By" line of an entry: the member, or the host itself.
pub fn by_line(by: Option<&str>) -> String {
    by.map_or("the host".to_owned(), mention::member)
}
