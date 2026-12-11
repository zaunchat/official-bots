//! What the bot does when something happens. Each file handles one kind of event; `lib.rs`
//! hands the event over.

pub mod channel_deleted;
pub mod ready;
pub mod timer;
pub mod voice_state;
