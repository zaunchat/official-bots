//! What the bot keeps in its storage: JSON under one key, with no prefix (the SDK's
//! [`Store`]). Nothing here is message text.

use zaun_bot::kv::{Backend, Store};

use crate::daily::Daily;

/// What `/quran-daily` set up: the channel, the hour and the last day posted
/// ([`crate::daily::Daily`]).
pub const DAILY: &str = "daily";

/// The daily aya's settings; the default when they are missing or unreadable (or the storage
/// is not granted).
pub fn load_daily() -> Daily {
    load(&Store::new(""))
}

/// Saves the daily aya's settings.
///
/// # Errors
/// Why they were not saved (the storage's error code: not granted, or full); callers say so or
/// log it.
pub fn save_daily(daily: &Daily) -> Result<(), String> {
    save(&Store::new(""), daily)
}

fn load<B: Backend>(store: &Store<B>) -> Daily {
    store.load_or_default(DAILY).unwrap_or_default()
}

fn save<B: Backend>(store: &Store<B>, daily: &Daily) -> Result<(), String> {
    store.save(DAILY, daily).map_err(|e| e.code)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::kv::Memory;

    use super::*;

    #[test]
    fn settings_stay_under_their_key_and_format() {
        let mem = Memory::new();
        let store = Store::with_backend("", mem.clone());
        // What older versions stored still loads.
        store
            .set(DAILY, br#"{"channel":"C1","hour":7,"last_day":20000}"#)
            .unwrap();
        let mut d = load(&store);
        assert_eq!(d.channel.as_deref(), Some("C1"));
        assert_eq!((d.hour, d.last_day), (7, Some(20000)));
        d.channel_name = Some("quran".to_owned());
        save(&store, &d).unwrap();
        assert_eq!(
            mem.dump(),
            [(
                "daily".to_owned(),
                br#"{"channel":"C1","channel_name":"quran","hour":7,"last_day":20000}"#.to_vec()
            )]
        );
    }

    #[test]
    fn missing_or_unreadable_settings_are_the_default() {
        let store = Store::with_backend("", Memory::new());
        assert_eq!(load(&store), Daily::default());
        store.set(DAILY, b"not json").unwrap();
        assert_eq!(load(&store), Daily::default());
    }
}
