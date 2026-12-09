//! What the bot keeps in its storage: JSON under one key. Nothing here is message text.

use serde::{Deserialize, Serialize};
use zaun_bot::storage;

/// What `/quran-daily` set up: the channel, the hour and the last day posted
/// ([`crate::daily::Daily`]).
pub const DAILY: &str = "daily";

/// Reads `key`; the default when it is missing or unreadable.
pub fn load<T: Default + for<'de> Deserialize<'de>>(key: &str) -> T {
    storage::get(key)
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes `value` under `key`.
///
/// # Errors
/// Why it was not saved (the storage is not granted or full); callers say so or log it.
pub fn save<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    storage::set(key, &bytes).map_err(|e| e.code)
}
