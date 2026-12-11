//! What the bot keeps in its storage, and where:
//!
//! - `settings`: the hubs ("join to create" channels) and how rooms behave (JSON,
//!   [`Settings`]);
//! - `room:<channel id>`: each room the bot made: its owner, who is in it, its locks and
//!   invitations (JSON, [`Room`]). Only channels listed here are ever deleted by the bot;
//! - `~timers:empty:<channel id>`: when an empty room is to be deleted (the SDK's
//!   [`Scheduler`](zaun_bot::Scheduler)).
//!
//! Nothing else about members is kept: a room's record goes with its channel.
//!
//! Storage goes through [`Backing`], the host's storage in a component and an in-memory map in
//! tests, so a test can stop the bot and start a new one over the same data.

use zaun_bot::kv::{Backend, HostStorage, Memory, Store};
use zaun_bot::types::HostError;

use crate::model::{Room, Settings};

const SETTINGS: &str = "settings";

/// The host's storage, or memory (tests).
#[derive(Debug, Clone)]
pub enum Backing {
    /// The host's storage (`storage_bytes`).
    Host(HostStorage),
    /// A map in memory, shared by its clones.
    Memory(Memory),
}

impl Default for Backing {
    fn default() -> Self {
        Self::Host(HostStorage)
    }
}

impl Backend for Backing {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, HostError> {
        match self {
            Self::Host(b) => b.get(key),
            Self::Memory(b) => b.get(key),
        }
    }
    fn set(&self, key: &str, value: &[u8]) -> Result<(), HostError> {
        match self {
            Self::Host(b) => b.set(key, value),
            Self::Memory(b) => b.set(key, value),
        }
    }
    fn delete(&self, key: &str) -> Result<(), HostError> {
        match self {
            Self::Host(b) => b.delete(key),
            Self::Memory(b) => b.delete(key),
        }
    }
    fn list_keys(
        &self,
        prefix: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<Vec<String>, HostError> {
        match self {
            Self::Host(b) => b.list_keys(prefix, after, limit),
            Self::Memory(b) => b.list_keys(prefix, after, limit),
        }
    }
}

/// The bot's storage.
#[derive(Debug, Clone, Default)]
pub struct Db {
    backing: Backing,
}

impl Db {
    /// Over `backing`.
    #[must_use]
    pub const fn new(backing: Backing) -> Self {
        Self { backing }
    }

    /// The storage under it, for the scheduler.
    #[must_use]
    pub fn backing(&self) -> Backing {
        self.backing.clone()
    }

    fn root(&self) -> Store<Backing> {
        Store::with_backend("", self.backing.clone())
    }

    fn rooms(&self) -> Store<Backing> {
        Store::with_backend("room", self.backing.clone())
    }

    /// The settings (the defaults when none are stored, or they are unreadable).
    #[must_use]
    pub fn settings(&self) -> Settings {
        self.root().load_or_default(SETTINGS).unwrap_or_default()
    }

    /// Writes the settings.
    ///
    /// # Errors
    /// The host's refusal (`QUOTA_EXCEEDED`, `NOT_GRANTED`).
    pub fn save_settings(&self, settings: &Settings) -> Result<(), HostError> {
        self.root().save(SETTINGS, settings)
    }

    /// Room `channel`, if the bot made it and still knows it.
    #[must_use]
    pub fn room(&self, channel: &str) -> Option<Room> {
        self.rooms().load(channel).ok().flatten()
    }

    /// Writes `room`.
    ///
    /// # Errors
    /// The host's refusal.
    pub fn save_room(&self, room: &Room) -> Result<(), HostError> {
        self.rooms().save(&room.channel, room)
    }

    /// Forgets room `channel`.
    pub fn forget_room(&self, channel: &str) {
        let _ = self.rooms().delete(channel);
    }

    /// Every room the bot made and still knows, in channel id order.
    #[must_use]
    pub fn all_rooms(&self) -> Vec<Room> {
        let store = self.rooms();
        store
            .keys()
            .unwrap_or_default()
            .iter()
            .filter_map(|k| store.load::<Room>(k).ok().flatten())
            .collect()
    }

    /// The room `member` owns, if any.
    #[must_use]
    pub fn room_of_owner(&self, member: &str) -> Option<Room> {
        self.all_rooms().into_iter().find(|r| r.owner == member)
    }

    /// The room `member` is in, as the bot last saw it.
    #[must_use]
    pub fn room_with(&self, member: &str) -> Option<Room> {
        self.all_rooms()
            .into_iter()
            .find(|r| r.occupants.iter().any(|m| m == member))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn rooms_and_settings_live_under_their_keys() {
        let memory = Memory::new();
        let db = Db::new(Backing::Memory(memory.clone()));
        let s = Settings {
            cooldown_s: 5,
            ..Settings::default()
        };
        db.save_settings(&s).unwrap();
        db.save_room(&Room::new("V1", "M1", "HUB", 0)).unwrap();
        let keys: Vec<String> = memory.dump().into_iter().map(|(k, _)| k).collect();
        assert_eq!(keys, ["room:V1", "settings"]);
        assert_eq!(db.settings().cooldown_s, 5);
        assert_eq!(db.room_of_owner("M1").unwrap().channel, "V1");
        db.forget_room("V1");
        assert!(db.room("V1").is_none());
    }

    #[test]
    fn unreadable_settings_are_the_defaults() {
        let memory = Memory::new();
        memory.set("settings", b"not json").unwrap();
        let db = Db::new(Backing::Memory(memory));
        assert_eq!(db.settings(), Settings::default());
    }
}
