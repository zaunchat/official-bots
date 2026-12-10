//! What the bot keeps in its storage: the owner's settings, as JSON under one key without a
//! prefix (the SDK's `kv::Store`).

use zaun_bot::kv::Store;

use crate::settings::Settings;

/// The settings: the channel, the message and the direct message.
const SETTINGS: &str = "settings";

/// Reads the settings; the defaults when they are missing or unreadable.
pub fn load() -> Settings {
    Store::new("").load_or_default(SETTINGS).unwrap_or_default()
}

/// Writes the settings.
///
/// # Errors
/// Why they weren't written (the host's error code), for the log.
pub fn save(settings: &Settings) -> Result<(), String> {
    Store::new("").save(SETTINGS, settings).map_err(|e| e.code)
}
