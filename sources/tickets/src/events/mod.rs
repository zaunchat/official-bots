//! What the bot does when something happens. Each file handles one kind of event; `lib.rs`
//! hands the event over.

pub mod direct_message;
pub mod message_deleted;
pub mod staff_message;

/// A member's name, for transcripts (their id when the host won't say).
fn display_name(member: &str) -> String {
    zaun_bot::community::get_member(member).map_or_else(|_| member.to_owned(), |m| m.display_name)
}
