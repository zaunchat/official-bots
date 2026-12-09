//! What the bot keeps in its storage: one JSON record per waiting reminder, under `r:<id>`
//! (the id of the `/remind` that set it). A reminder is deleted once it is sent or cancelled.

use serde::{Deserialize, Serialize};
use zaun_bot::storage;

/// The prefix of every reminder's key.
pub const PREFIX: &str = "r:";
/// The most reminders the bot keeps in one community.
pub const TOTAL: usize = 5000;

/// A reminder as stored under `r:<id>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reminder {
    /// Who set it, and who is mentioned when it is due.
    pub member: String,
    /// The channel it was set in, where it is sent.
    pub channel: String,
    /// What to remind them of.
    pub text: String,
    /// When it is due, Unix seconds.
    pub due: u64,
}

/// The key a reminder set by the interaction `interaction_id` is stored under.
pub fn key(interaction_id: &str) -> String {
    format!("{PREFIX}{interaction_id}")
}

/// Every reminder's key, read a page at a time (stopping well past [`TOTAL`]).
pub fn all_keys() -> Vec<String> {
    let mut keys = Vec::new();
    let mut after: Option<String> = None;
    while let Ok(page) = storage::list_keys(PREFIX, after.as_deref(), 500) {
        let done = page.len() < 500;
        after = page.last().cloned();
        keys.extend(page);
        if done || keys.len() >= TOTAL * 2 {
            break;
        }
    }
    keys
}

/// Reads the reminder under `key`; none when it is missing or unreadable.
pub fn load(key: &str) -> Option<Reminder> {
    let bytes = storage::get(key).ok()??;
    serde_json::from_slice(&bytes).ok()
}

/// Writes `reminder` under `key`.
///
/// # Errors
/// Why it wasn't written (the host's error code), for the log.
pub fn save(key: &str, reminder: &Reminder) -> Result<(), String> {
    serde_json::to_vec(reminder)
        .map_err(|e| e.to_string())
        .and_then(|b| storage::set(key, &b).map_err(|e| e.code))
}

/// Deletes the reminder under `key`, if it is there.
pub fn delete(key: &str) {
    let _ = storage::delete(key);
}

/// The reminders `member` set, soonest first, with their keys.
pub fn mine(member: &str) -> Vec<(String, Reminder)> {
    let mut list: Vec<(String, Reminder)> = all_keys()
        .into_iter()
        .filter_map(|k| load(&k).map(|r| (k, r)))
        .filter(|(_, r)| r.member == member)
        .collect();
    list.sort_by_key(|(_, r)| r.due);
    list
}
