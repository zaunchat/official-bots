//! What the bot keeps in its storage: each open poll as JSON under `poll:<id>` (the SDK's
//! `kv::Store`, namespace `poll`), where the id is the `/poll` interaction's. A closed poll's
//! key is deleted.

use zaun_bot::kv::Store;

use crate::model::Poll;

fn polls() -> Store {
    Store::new("poll")
}

/// Reads poll `id`; `None` when it is closed (gone) or unreadable.
pub fn load(id: &str) -> Option<Poll> {
    polls().load(id).ok().flatten()
}

/// Writes poll `id`.
///
/// # Errors
/// The host's error code.
pub fn save(id: &str, poll: &Poll) -> Result<(), String> {
    polls().save(id, poll).map_err(|e| e.code)
}

/// Deletes poll `id`. A failure is ignored: the poll is shown as closed either way.
pub fn delete(id: &str) {
    let _ = polls().delete(id);
}
