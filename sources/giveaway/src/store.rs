//! What the bot keeps in its storage:
//!
//! - `g:<number>`: each giveaway (JSON, [`Giveaway`]), the number zero-padded so keys list in
//!   order;
//! - `e:<number>`: who entered it (JSON, [`Entrants`]);
//! - `next`: the number the next giveaway gets.
//!
//! A cancelled giveaway is deleted at once; an ended one after 7 days, or sooner when more than
//! 10 have ended (`model::to_forget`).

use serde::Serialize;
use serde::de::DeserializeOwned;
use zaun_bot::storage;

use crate::model::{Entrants, Giveaway};

const GIVEAWAY: &str = "g:";
const ENTRANTS: &str = "e:";
const NEXT: &str = "next";

fn key(prefix: &str, number: u32) -> String {
    format!("{prefix}{number:010}")
}

fn read<T: DeserializeOwned>(key: &str) -> Option<T> {
    let bytes = storage::get(key).ok()??;
    serde_json::from_slice(&bytes).ok()
}

fn write<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    storage::set(key, &bytes).map_err(|e| e.code)
}

/// Giveaway `number`; none when it is gone or unreadable.
pub fn load(number: u32) -> Option<Giveaway> {
    read(&key(GIVEAWAY, number))
}

/// Writes `giveaway`.
///
/// # Errors
/// The host's error code (`QUOTA_EXCEEDED`, `NOT_GRANTED`…), for the log.
pub fn save(giveaway: &Giveaway) -> Result<(), String> {
    write(&key(GIVEAWAY, giveaway.number), giveaway)
}

/// Who entered giveaway `number` (nobody when none are stored).
pub fn entrants(number: u32) -> Entrants {
    read(&key(ENTRANTS, number)).unwrap_or_default()
}

/// Writes who entered giveaway `number`.
///
/// # Errors
/// The host's error code, for the log.
pub fn save_entrants(number: u32, entrants: &Entrants) -> Result<(), String> {
    write(&key(ENTRANTS, number), entrants)
}

/// Deletes giveaway `number` and its entrants.
pub fn delete(number: u32) {
    let _ = storage::delete(&key(GIVEAWAY, number));
    let _ = storage::delete(&key(ENTRANTS, number));
}

/// Takes the next giveaway number.
///
/// # Errors
/// The host's error code, when the counter can't be written.
pub fn next_number() -> Result<u32, String> {
    let n: u32 = read(NEXT).unwrap_or(1).max(1);
    write(NEXT, &(n.saturating_add(1)))?;
    Ok(n)
}

/// Every stored giveaway, oldest first.
pub fn all() -> Vec<Giveaway> {
    let mut list = Vec::new();
    let mut after: Option<String> = None;
    while let Ok(page) = storage::list_keys(GIVEAWAY, after.as_deref(), 200) {
        let done = page.len() < 200;
        after = page.last().cloned();
        list.extend(page.iter().filter_map(|k| read::<Giveaway>(k)));
        // Far more than the limits allow (20 running, 10 ended): stop rather than loop.
        if done || list.len() >= 1000 {
            break;
        }
    }
    list
}
