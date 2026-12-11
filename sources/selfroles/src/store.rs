//! What the bot keeps in its storage:
//!
//! - `m:<number>`: each menu (JSON, [`Menu`]), the number zero-padded so keys list in order;
//! - `next`: the number the next menu gets;
//! - `allowed`: the roles the community owner allowed despite dangerous permissions (JSON
//!   list of role ids).
//!
//! Nothing else: who picked what is the members' roles themselves.

use zaun_bot::kv::{Backend, HostStorage, Memory, Store};
use zaun_bot::types::HostError;

use crate::model::Menu;

/// Where the bytes go: the host's storage, or memory in tests.
#[derive(Debug, Clone)]
pub enum Backing {
    Host(HostStorage),
    // Only tests build it.
    #[cfg_attr(not(test), allow(dead_code))]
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

const NEXT: &str = "next";
const ALLOWED: &str = "allowed";

/// The bot's storage.
#[derive(Debug, Clone, Default)]
pub struct Db {
    backing: Backing,
}

impl Db {
    /// Over `memory` (tests).
    #[must_use]
    #[cfg_attr(not(test), allow(dead_code))]
    pub const fn memory(memory: Memory) -> Self {
        Self {
            backing: Backing::Memory(memory),
        }
    }

    fn menus(&self) -> Store<Backing> {
        Store::with_backend("m", self.backing.clone())
    }

    fn root(&self) -> Store<Backing> {
        Store::with_backend("", self.backing.clone())
    }

    /// Menu `id`; `None` when it is gone or unreadable.
    #[must_use]
    pub fn load(&self, id: u32) -> Option<Menu> {
        self.menus().load(&key(id)).ok().flatten()
    }

    /// Writes `menu`.
    ///
    /// # Errors
    /// The host's refusal (`QUOTA_EXCEEDED`, `NOT_GRANTED`…).
    pub fn save(&self, menu: &Menu) -> Result<(), HostError> {
        self.menus().save(&key(menu.id), menu)
    }

    /// Deletes menu `id`.
    pub fn delete(&self, id: u32) {
        let _ = self.menus().delete(&key(id));
    }

    /// Every menu, oldest first.
    #[must_use]
    pub fn all(&self) -> Vec<Menu> {
        let store = self.menus();
        store
            .keys()
            .unwrap_or_default()
            .iter()
            .filter_map(|k| store.load(k).ok().flatten())
            .collect()
    }

    /// Takes the next menu number.
    ///
    /// # Errors
    /// The host's refusal.
    pub fn next_id(&self) -> Result<u32, HostError> {
        let root = self.root();
        let n = root.load_or_default::<u32>(NEXT).unwrap_or_default().max(1);
        root.save(NEXT, &n.saturating_add(1))?;
        Ok(n)
    }

    /// The roles the owner allowed despite dangerous permissions.
    #[must_use]
    pub fn allowed(&self) -> Vec<String> {
        self.root().load_or_default(ALLOWED).unwrap_or_default()
    }

    /// Writes the allowed roles.
    ///
    /// # Errors
    /// The host's refusal.
    pub fn set_allowed(&self, roles: &[String]) -> Result<(), HostError> {
        self.root().save(ALLOWED, roles)
    }
}

/// A menu number as a key, zero-padded so keys list in order.
fn key(id: u32) -> String {
    format!("{id:010}")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::model::{Mode, Style};

    #[test]
    fn menus_round_trip_and_list_in_order() {
        let memory = Memory::new();
        let db = Db::memory(memory.clone());
        assert_eq!(db.next_id().unwrap(), 1);
        assert_eq!(db.next_id().unwrap(), 2);
        for id in [10, 2] {
            db.save(&Menu {
                id,
                title: format!("T{id}"),
                description: None,
                mode: Mode::Single,
                style: Style::Select,
                required_role: None,
                max: None,
                channel: "C".to_owned(),
                message: None,
                roles: vec![],
            })
            .unwrap();
        }
        let again = Db::memory(memory.clone());
        let ids: Vec<u32> = again.all().iter().map(|m| m.id).collect();
        assert_eq!(ids, [2, 10]);
        assert_eq!(again.load(10).unwrap().title, "T10");
        again.delete(10);
        assert!(again.load(10).is_none());
        let keys: Vec<String> = memory.dump().into_iter().map(|(k, _)| k).collect();
        assert_eq!(keys, ["m:0000000002", "next"]);
    }

    #[test]
    fn allowed_roles() {
        let db = Db::memory(Memory::new());
        assert!(db.allowed().is_empty());
        db.set_allowed(&["R".to_owned()]).unwrap();
        assert_eq!(db.allowed(), ["R"]);
    }
}
