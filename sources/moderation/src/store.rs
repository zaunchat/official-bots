//! What the bot keeps in its storage: JSON under a few keys. Message text is kept only inside
//! the mod log itself, never here. The keys have no prefix (the SDK's `kv::Store::new("")`).

use serde::Serialize;
use serde::de::DeserializeOwned;
use zaun_bot::kv::Store;

/// The settings (`settings::Settings`).
pub const SETTINGS: &str = "settings";
/// The recent bans, for `/unban`'s suggestions (`bans::BanRecord`).
pub const BANS: &str = "bans";
/// The messages whose edits the mod log quotes, oldest first.
pub const EDIT_RING: &str = "edit-ring";

/// Where a member's warnings are kept (`settings::Warnings`).
pub fn warnings(member: &str) -> String {
    format!("warns:{member}")
}

/// Where the mod-log entries that quote an edit of `message` are listed
/// (`edit_entries::EditEntry`).
pub fn edit(message: &str) -> String {
    format!("edit:{message}")
}

/// Reads `key`; none when it is missing or unreadable.
pub fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    Store::new("").load(key).ok().flatten()
}

/// Writes `value` under `key`.
///
/// # Errors
/// The reason it wasn't written, for the bot's log.
pub fn save<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    Store::new("").save(key, value).map_err(|e| e.code)
}

/// Deletes `key`.
///
/// # Errors
/// The host's error code, for the bot's log.
pub fn delete(key: &str) -> Result<(), String> {
    Store::new("").delete(key).map_err(|e| e.code)
}
