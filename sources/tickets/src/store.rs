//! What the bot keeps in its storage: JSON under a few keys.
//!
//! - `config`: what the community set up ([`Settings`](crate::model::Settings));
//! - `counter`: the number of the last ticket opened (kept from 1.0, so numbers go on);
//! - `tickets`: the numbers of the tickets whose channel still exists;
//! - `t:<number>`: each of those tickets, deleted with its channel.
//!
//! 1.0's keys (`settings`, `open`, `ticket:<number>`) are read once by [`crate::migrate`] and
//! then deleted. The keys have no prefix (the SDK's [`Store`] with an empty namespace).

use std::collections::BTreeMap;

use serde::Serialize;
use serde::de::DeserializeOwned;
use zaun_bot::kv::Store;
use zaun_bot::log_info;

use crate::model::Ticket;

/// The settings.
pub const CONFIG: &str = "config";
/// The number of the last ticket opened.
pub const COUNTER: &str = "counter";
/// The numbers of the tickets whose channel still exists.
const TICKETS: &str = "tickets";
/// 1.0's settings.
pub const OLD_SETTINGS: &str = "settings";
/// 1.0's open tickets (their numbers).
pub const OLD_OPEN: &str = "open";

/// Where ticket `n` is kept.
fn ticket_key(n: u32) -> String {
    format!("t:{n}")
}

/// Where 1.0 kept ticket `n`.
pub fn old_ticket_key(n: u32) -> String {
    format!("ticket:{n}")
}

/// The bot's storage, keys as they are.
fn store() -> Store {
    Store::new("")
}

/// Reads `key`; none when it is missing or unreadable.
pub fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    store().load(key).ok().flatten()
}

/// Writes `value` under `key`.
///
/// # Errors
/// Why it was not saved (the storage is full or not granted).
pub fn save<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    store().save(key, value).map_err(|e| e.code)
}

/// Deletes `key`.
pub fn delete(key: &str) {
    let _ = store().delete(key);
}

/// The next ticket number, saved before the ticket is made so it is never given twice.
pub fn next_number() -> u32 {
    let n = load::<u32>(COUNTER).unwrap_or(0).saturating_add(1);
    if let Err(code) = save(COUNTER, &n) {
        log_info!("ticket counter not saved: {code}");
    }
    n
}

/// The tickets whose channel still exists, by number.
pub fn load_tickets() -> BTreeMap<u32, Ticket> {
    let numbers: Vec<u32> = load(TICKETS).unwrap_or_default();
    numbers
        .into_iter()
        .filter_map(|n| load::<Ticket>(&ticket_key(n)).map(|t| (n, t)))
        .collect()
}

/// Writes one ticket and the list of numbers. A failure is logged: the bot keeps working
/// from memory.
pub fn save_ticket(t: &Ticket, all: &BTreeMap<u32, Ticket>) {
    if let Err(code) = save(&ticket_key(t.number), t) {
        log_info!("ticket {} not saved: {code}", t.number);
    }
    save_list(all);
}

/// Forgets a ticket whose channel is gone.
pub fn forget_ticket(n: u32, all: &BTreeMap<u32, Ticket>) {
    delete(&ticket_key(n));
    save_list(all);
}

fn save_list(all: &BTreeMap<u32, Ticket>) {
    let numbers: Vec<u32> = all.keys().copied().collect();
    if let Err(code) = save(TICKETS, &numbers) {
        log_info!("ticket list not saved: {code}");
    }
}
