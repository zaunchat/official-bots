//! What the bot does when something happens. Each file handles one kind of event; `lib.rs`
//! hands the event over. Both are safe to receive twice: they compare with what is stored.

pub mod role_deleted;
pub mod role_updated;
