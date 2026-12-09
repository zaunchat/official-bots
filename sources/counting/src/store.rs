//! What the bot keeps in its storage: JSON under a few keys. Nothing here is message text.

use serde::{Deserialize, Serialize};
use zaun_bot::log_info;
use zaun_bot::storage;

/// The game: the count, the best, the channel, who counted last.
pub const GAME: &str = "game";
/// The notices waiting to be deleted.
pub const NOTICES: &str = "notices";

/// Reads `key`; the default when it is missing or unreadable.
pub fn load<T: Default + for<'de> Deserialize<'de>>(key: &str) -> T {
    storage::get(key)
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes `value` under `key`. A failure is logged and returned (the host's error code): the
/// bot keeps working from memory, but forgets the change when it restarts.
pub fn save<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    let result = serde_json::to_vec(value)
        .map_err(|e| e.to_string())
        .and_then(|bytes| storage::set(key, &bytes).map_err(|e| e.code.to_string()));
    if let Err(e) = &result {
        log_info!("{key} not saved: {e}");
    }
    result
}
