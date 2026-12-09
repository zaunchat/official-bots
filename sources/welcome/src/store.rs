//! What the bot keeps in its storage: the owner's settings, as JSON under one key.

use zaun_bot::storage;

use crate::settings::Settings;

/// The settings: the channel, the message and the direct message.
const SETTINGS: &str = "settings";

/// Reads the settings; the defaults when they are missing or unreadable.
pub fn load() -> Settings {
    storage::get(SETTINGS)
        .ok()
        .flatten()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Writes the settings.
///
/// # Errors
/// Why they weren't written (the host's error code), for the log.
pub fn save(settings: &Settings) -> Result<(), String> {
    let bytes = serde_json::to_vec(settings).map_err(|e| e.to_string())?;
    storage::set(SETTINGS, &bytes).map_err(|e| e.code)
}
