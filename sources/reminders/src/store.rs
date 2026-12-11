//! What the bot keeps in its storage: one JSON record per waiting reminder, under `r:<id>`
//! (the id of the `/remind` that set it). A reminder is deleted once it is sent or cancelled.

use serde::{Deserialize, Serialize};
use zaun_bot::kv::Store;

/// The prefix of every reminder's key.
pub const PREFIX: &str = "r:";
/// The most reminders the bot keeps in one community.
pub const TOTAL: usize = 5000;

/// A reminder as stored under `r:<id>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reminder {
    /// Who set it, and who is mentioned when it is due.
    pub member: String,
    /// The channel it was set in, where it is sent.
    pub channel: String,
    /// What to remind them of.
    pub text: String,
    /// When it is due, Unix seconds.
    pub due: u64,
}

/// The key a reminder set by the interaction `interaction_id` is stored under.
pub fn key(interaction_id: &str) -> String {
    format!("{PREFIX}{interaction_id}")
}

/// Every reminder's full key (`r:<id>`); none when storage can't be read.
pub fn all_keys() -> Vec<String> {
    Store::new("r")
        .keys()
        .unwrap_or_default()
        .into_iter()
        .map(|id| format!("{PREFIX}{id}"))
        .collect()
}

/// The bot's storage, without a namespace: keys are the full `r:<id>`, as timer tags and the
/// cancel menu carry them.
fn store() -> Store {
    Store::new("")
}

/// Reads the reminder under `key`; none when it is missing or unreadable.
pub fn load(key: &str) -> Option<Reminder> {
    store().load(key).ok().flatten()
}

/// Writes `reminder` under `key`.
///
/// # Errors
/// Why it wasn't written (the host's error code), for the log.
pub fn save(key: &str, reminder: &Reminder) -> Result<(), String> {
    store().save(key, reminder).map_err(|e| e.code)
}

/// Deletes the reminder under `key`, if it is there.
pub fn delete(key: &str) {
    let _ = store().delete(key);
}

/// The reminders `member` set, soonest first, with their keys.
pub fn mine(member: &str) -> Vec<(String, Reminder)> {
    let mut list: Vec<(String, Reminder)> = all_keys()
        .into_iter()
        .filter_map(|k| load(&k).map(|r| (k, r)))
        .filter(|(_, r)| r.member == member)
        .collect();
    list.sort_by_key(|(_, r)| r.due);
    list
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::kv::{Memory, Store};

    use super::*;

    /// A record written by the bot before it used `kv::Store` still loads, under the same key,
    /// and is written back byte for byte.
    #[test]
    fn records_keep_their_keys_and_json() {
        let old = br#"{"member":"m1","channel":"c1","text":"tea","due":1765375380}"#;
        let memory = Memory::default();
        let store = Store::with_backend("", memory.clone());
        store.set(&key("i1"), old).unwrap();
        let r: Reminder = store.load("r:i1").unwrap().unwrap();
        assert_eq!((r.member.as_str(), r.due), ("m1", 1_765_375_380));
        store.save("r:i2", &r).unwrap();
        assert_eq!(store.get("r:i2").unwrap().unwrap(), old);
        let raw = Store::with_backend("r", memory);
        assert_eq!(raw.keys().unwrap(), ["i1", "i2"]);
    }

    /// Every reminder's key comes back whole (`r:<id>`), from the host's `r:` keys, as timer
    /// tags and the cancel menu carry them; unreadable storage lists none.
    #[test]
    fn all_keys_are_full_keys() {
        zaun_bot::testing::reset();
        let page: Result<Vec<String>, zaun_bot::types::HostError> =
            Ok(vec!["r:i1".to_owned(), "r:i2".to_owned()]);
        zaun_bot::testing::answer("storage.list_keys", page);
        assert_eq!(all_keys(), ["r:i1", "r:i2"]);
        let calls = zaun_bot::testing::calls();
        assert_eq!(calls[0].name, "storage.list_keys");
        assert_eq!(calls[0].args[0], "\"r:\"");

        let refused: Result<Vec<String>, zaun_bot::types::HostError> =
            Err(zaun_bot::types::HostError {
                code: "FORBIDDEN".to_owned(),
                detail: None,
                retry_after_ms: None,
            });
        zaun_bot::testing::answer("storage.list_keys", refused);
        assert!(all_keys().is_empty());
    }
}
