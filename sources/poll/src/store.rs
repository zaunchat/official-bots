//! What the bot keeps in its storage: each open poll as JSON under `poll:<id>`, where the id
//! is the `/poll` interaction's. A closed poll's key is deleted.

use zaun_bot::storage;

use crate::model::Poll;

fn key(id: &str) -> String {
    format!("poll:{id}")
}

/// Reads poll `id`; `None` when it is closed (gone) or unreadable.
pub fn load(id: &str) -> Option<Poll> {
    let bytes = storage::get(&key(id)).ok()??;
    serde_json::from_slice(&bytes).ok()
}

/// Writes poll `id`.
///
/// # Errors
/// The host's error code, or why the poll couldn't be written as JSON.
pub fn save(id: &str, poll: &Poll) -> Result<(), String> {
    let bytes = serde_json::to_vec(poll).map_err(|e| e.to_string())?;
    storage::set(&key(id), &bytes).map_err(|e| e.code)
}

/// Deletes poll `id`. A failure is ignored: the poll is shown as closed either way.
pub fn delete(id: &str) {
    let _ = storage::delete(&key(id));
}
