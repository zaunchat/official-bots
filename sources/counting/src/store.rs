//! What the bot keeps in its storage: JSON under a few keys, without a prefix (the SDK's
//! `kv::Store`). Nothing here is message text.

use serde::Serialize;
use serde::de::DeserializeOwned;
use zaun_bot::kv::Store;
use zaun_bot::log_info;

/// The game: the count, the best, the channel, who counted last.
pub const GAME: &str = "game";
/// The notices waiting to be deleted.
pub const NOTICES: &str = "notices";

/// Reads `key`; the default when it is missing or unreadable.
pub fn load<T: Default + DeserializeOwned>(key: &str) -> T {
    Store::new("").load_or_default(key).unwrap_or_default()
}

/// Writes `value` under `key`. A failure is logged and returned (the host's error code): the
/// bot keeps working from memory, but forgets the change when it restarts.
pub fn save<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    Store::new("").save(key, value).map_err(|e| {
        log_info!("{key} not saved: {}", e.code);
        e.code
    })
}
