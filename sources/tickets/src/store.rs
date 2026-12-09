//! What the bot keeps in its storage: JSON under a few keys.
//!
//! - `settings`: what the community set up ([`Settings`](crate::model::Settings));
//! - `counter`: the number of the last ticket opened;
//! - `open`: the numbers of the open tickets;
//! - `ticket:<number>`: each open ticket with its conversation, deleted when it closes.

use std::collections::BTreeMap;

use serde::Serialize;
use serde::de::DeserializeOwned;
use zaun_bot::log_info;
use zaun_bot::storage;

use crate::model::Ticket;

/// The settings.
pub const SETTINGS: &str = "settings";
/// The number of the last ticket opened.
pub const COUNTER: &str = "counter";
/// The numbers of the open tickets.
const OPEN: &str = "open";

/// Where ticket `n` is kept while it is open.
fn ticket_key(n: u32) -> String {
    format!("ticket:{n}")
}

/// Reads `key`; none when it is missing or unreadable.
pub fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    storage::get(key)
        .ok()
        .flatten()
        .and_then(|b| serde_json::from_slice(&b).ok())
}

/// Writes `value` under `key`.
///
/// # Errors
/// Why it was not saved (the storage is full or not granted).
pub fn save<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    storage::set(key, &bytes).map_err(|e| e.code)
}

/// The open tickets, by number.
pub fn load_open() -> BTreeMap<u32, Ticket> {
    let numbers: Vec<u32> = load(OPEN).unwrap_or_default();
    numbers
        .into_iter()
        .filter_map(|n| load::<Ticket>(&ticket_key(n)).map(|t| (n, t)))
        .collect()
}

/// Writes the list of open tickets (their numbers). A failure is logged.
pub fn save_open(open: &BTreeMap<u32, Ticket>) {
    let numbers: Vec<u32> = open.keys().copied().collect();
    if let Err(code) = save(OPEN, &numbers) {
        log_info!("open tickets not saved: {code}");
    }
}

/// Writes one ticket. A failure is logged: the bot keeps working from memory.
pub fn save_ticket(t: &Ticket) {
    if let Err(code) = save(&ticket_key(t.number), t) {
        log_info!("ticket {} not saved: {code}", t.number);
    }
}

/// Deletes a closed ticket.
pub fn delete_ticket(n: u32) {
    let _ = storage::delete(&ticket_key(n));
}
