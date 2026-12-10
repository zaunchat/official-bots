//! What the bot keeps in its storage:
//!
//! - `g:<number>`: each giveaway (JSON, [`Giveaway`]), the number zero-padded so keys list in
//!   order;
//! - `e:<number>`: who entered it (JSON, [`Entrants`]);
//! - `next`: the number the next giveaway gets.
//!
//! A cancelled giveaway is deleted at once; an ended one after 7 days, or sooner when more than
//! 10 have ended (`model::to_forget`).

use zaun_bot::kv::Store;

use crate::model::{Entrants, Giveaway};

const NEXT: &str = "next";

/// The giveaways (`g:`), their entrants (`e:`), and keys without a prefix (`next`).
fn giveaways() -> Store {
    Store::new("g")
}
fn entrants_of() -> Store {
    Store::new("e")
}
fn root() -> Store {
    Store::new("")
}

/// A giveaway's number as a key, zero-padded so keys list in order.
fn key(number: u32) -> String {
    format!("{number:010}")
}

/// Giveaway `number`; none when it is gone or unreadable.
pub fn load(number: u32) -> Option<Giveaway> {
    giveaways().load(&key(number)).ok().flatten()
}

/// Writes `giveaway`.
///
/// # Errors
/// The host's error code (`QUOTA_EXCEEDED`, `NOT_GRANTED`…), for the log.
pub fn save(giveaway: &Giveaway) -> Result<(), String> {
    giveaways()
        .save(&key(giveaway.number), giveaway)
        .map_err(|e| e.code)
}

/// Who entered giveaway `number` (nobody when none are stored, or unreadable).
pub fn entrants(number: u32) -> Entrants {
    entrants_of()
        .load_or_default(&key(number))
        .unwrap_or_default()
}

/// Writes who entered giveaway `number`.
///
/// # Errors
/// The host's error code, for the log.
pub fn save_entrants(number: u32, entrants: &Entrants) -> Result<(), String> {
    entrants_of()
        .save(&key(number), entrants)
        .map_err(|e| e.code)
}

/// Deletes giveaway `number` and its entrants.
pub fn delete(number: u32) {
    let _ = giveaways().delete(&key(number));
    let _ = entrants_of().delete(&key(number));
}

/// Takes the next giveaway number.
///
/// # Errors
/// The host's error code, when the counter can't be written.
pub fn next_number() -> Result<u32, String> {
    let n = root()
        .load_or_default::<u32>(NEXT)
        .unwrap_or_default()
        .max(1);
    root()
        .save(NEXT, &n.saturating_add(1))
        .map_err(|e| e.code)?;
    Ok(n)
}

/// Every stored giveaway, oldest first (none when the host won't list them).
pub fn all() -> Vec<Giveaway> {
    let store = giveaways();
    let keys = store.keys().unwrap_or_default();
    keys.iter()
        .filter_map(|k| store.load(k).ok().flatten())
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use zaun_bot::kv::Memory;

    #[test]
    fn keys_are_those_stored_before() {
        assert_eq!(giveaways().key(&key(7)), "g:0000000007");
        assert_eq!(entrants_of().key(&key(7)), "e:0000000007");
        assert_eq!(root().key(NEXT), "next");
    }

    #[test]
    fn values_stored_before_still_read() {
        let memory = Memory::new();
        let raw = Store::with_backend("", memory.clone());
        // As 1.0.0 wrote them: plain JSON under the full keys.
        raw.set("next", b"5").unwrap();
        raw.set("e:0000000007", br#"{"m1":"Ana","m2":"Bo"}"#)
            .unwrap();
        raw.set("g:0000000007", b"not json").unwrap();
        let next: u32 = raw.load_or_default(NEXT).unwrap();
        assert_eq!(next, 5);
        let e: Entrants = Store::with_backend("e", memory.clone())
            .load_or_default(&key(7))
            .unwrap();
        assert_eq!(e.0.len(), 2);
        let g = Store::with_backend("g", memory.clone());
        assert_eq!(g.keys().unwrap(), ["0000000007"]);
        // Unreadable stays "none", as before.
        assert!(g.load::<Giveaway>(&key(7)).ok().flatten().is_none());
        // And what is written now is what 1.0.0 wrote.
        raw.save(NEXT, &6u32).unwrap();
        assert_eq!(raw.get(NEXT).unwrap().unwrap(), b"6");
    }
}
