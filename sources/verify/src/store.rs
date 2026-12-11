//! What the bot keeps in its storage, and where its storage and timers come from (the host's,
//! or memory and a recording clock in tests):
//!
//! - `settings`: the [`Settings`];
//! - `raid`: until when the community is under a raid ([`RaidState`]);
//! - `p:<member>`: a member's open challenge ([`Pending`]): its kind, the answer, when it
//!   expires and the picture's message; deleted when answered, failed or expired;
//! - `t:<member>`: a member's failed tries and cooldown ([`Tries`]), forgotten an hour after
//!   the last change;
//! - `~timers:kick:<member>`: when an unverified member is kicked (only the id and the time);
//!   `~timers:sweep`: the minute-by-minute cleanup.
//!
//! Nothing else about members is kept: no names, no answers they typed.

use std::cell::RefCell;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use zaun_bot::Scheduler;
use zaun_bot::kv::{Backend, HostStorage, Memory, Store};
use zaun_bot::schedule::{HostTimers, NAMESPACE, Timers};
use zaun_bot::types::{HostError, Id};

use crate::challenge::{Kind, Tries};
use crate::settings::Settings;

/// The bot's storage: the host's, or memory in tests (clones share it).
#[derive(Debug, Clone)]
pub enum Backing {
    Host(HostStorage),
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

/// A timer a test armed: its id, delay or period (ms), tag, and whether it repeats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Armed {
    pub id: u64,
    pub ms: u64,
    pub tag: String,
    pub repeats: bool,
}

/// The timers tests see: armed and not cancelled.
#[derive(Debug, Default)]
pub struct FakeTimers {
    pub next: u64,
    pub armed: Vec<Armed>,
}

/// The bot's timers: the host's, or a recording fake in tests.
#[derive(Debug, Clone)]
pub enum Clockwork {
    Host(HostTimers),
    Fake(Rc<RefCell<FakeTimers>>),
}

impl Clockwork {
    fn arm(f: &Rc<RefCell<FakeTimers>>, ms: u64, tag: &str, repeats: bool) -> u64 {
        let mut f = f.borrow_mut();
        f.next += 1;
        let id = f.next;
        f.armed.push(Armed {
            id,
            ms,
            tag: tag.to_owned(),
            repeats,
        });
        id
    }
}

impl Timers for Clockwork {
    fn after(&self, ms: u64, tag: &str) -> Result<u64, HostError> {
        match self {
            Self::Host(t) => t.after(ms, tag),
            Self::Fake(f) => Ok(Self::arm(f, ms, tag, false)),
        }
    }
    fn every(&self, ms: u64, tag: &str) -> Result<u64, HostError> {
        match self {
            Self::Host(t) => t.every(ms, tag),
            Self::Fake(f) => Ok(Self::arm(f, ms, tag, true)),
        }
    }
    fn cancel(&self, id: u64) {
        match self {
            Self::Host(t) => t.cancel(id),
            Self::Fake(f) => f.borrow_mut().armed.retain(|a| a.id != id),
        }
    }
}

/// A member's open challenge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    pub kind: Kind,
    /// The code or the thing to press; empty for the question (its answers are in the
    /// settings).
    pub answer: String,
    /// Answers after this are refused (Unix ms).
    pub expires_at: u64,
    /// The picture's message (channel, message), deleted with the challenge.
    pub message: Option<(Id, Id)>,
}

/// Until when the community is under a raid, and whether the staff were told it started.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaidState {
    /// Unix ms; 0: no raid.
    pub until: u64,
}

/// The bot's storage, by kind of record.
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

    fn root(&self) -> Store<Backing> {
        Store::with_backend("", self.backing.clone())
    }
    fn pending_store(&self) -> Store<Backing> {
        Store::with_backend("p", self.backing.clone())
    }
    fn tries_store(&self) -> Store<Backing> {
        Store::with_backend("t", self.backing.clone())
    }

    /// The timers, kept here so they survive restarts.
    #[must_use]
    pub fn scheduler(&self, clock: Clockwork) -> Scheduler<Backing, Clockwork> {
        Scheduler::with(Store::with_backend(NAMESPACE, self.backing.clone()), clock)
    }

    /// The settings (the defaults when none are stored or they can't be read).
    #[must_use]
    pub fn settings(&self) -> Settings {
        self.root().load_or_default("settings").unwrap_or_default()
    }

    /// Saves the settings.
    ///
    /// # Errors
    /// The host's refusal.
    pub fn save_settings(&self, s: &Settings) -> Result<(), HostError> {
        self.root().save("settings", s)
    }

    /// The raid state.
    #[must_use]
    pub fn raid(&self) -> RaidState {
        self.root().load_or_default("raid").unwrap_or_default()
    }

    /// Saves the raid state.
    pub fn save_raid(&self, r: RaidState) {
        let _ = self.root().save("raid", &r);
    }

    /// Member `id`'s open challenge.
    #[must_use]
    pub fn pending(&self, id: &str) -> Option<Pending> {
        self.pending_store().load(id).ok().flatten()
    }

    /// Saves member `id`'s open challenge.
    ///
    /// # Errors
    /// The host's refusal.
    pub fn save_pending(&self, id: &str, p: &Pending) -> Result<(), HostError> {
        self.pending_store().save(id, p)
    }

    /// Forgets member `id`'s open challenge.
    pub fn drop_pending(&self, id: &str) {
        let _ = self.pending_store().delete(id);
    }

    /// Every member with an open challenge.
    #[must_use]
    pub fn pending_members(&self) -> Vec<String> {
        self.pending_store().keys().unwrap_or_default()
    }

    /// Member `id`'s tries.
    #[must_use]
    pub fn tries(&self, id: &str) -> Tries {
        self.tries_store().load_or_default(id).unwrap_or_default()
    }

    /// Saves member `id`'s tries.
    pub fn save_tries(&self, id: &str, t: &Tries) {
        let _ = self.tries_store().save(id, t);
    }

    /// Forgets member `id`'s tries.
    pub fn drop_tries(&self, id: &str) {
        let _ = self.tries_store().delete(id);
    }

    /// Every member with a tries record.
    #[must_use]
    pub fn tries_members(&self) -> Vec<String> {
        self.tries_store().keys().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn records_read_back_over_one_memory() {
        let memory = Memory::new();
        let db = Db::new(Backing::Memory(memory.clone()));
        let p = Pending {
            kind: Kind::Captcha,
            answer: "AC3K9".to_owned(),
            expires_at: 5,
            message: Some(("C".to_owned(), "M".to_owned())),
        };
        db.save_pending("M1", &p).unwrap();
        db.save_raid(RaidState { until: 9 });
        let again = Db::new(Backing::Memory(memory.clone()));
        assert_eq!(again.pending("M1"), Some(p));
        assert_eq!(again.raid().until, 9);
        assert_eq!(again.pending_members(), ["M1"]);
        let keys: Vec<String> = memory.dump().into_iter().map(|(k, _)| k).collect();
        assert_eq!(keys, ["p:M1", "raid"]);
        again.drop_pending("M1");
        assert!(again.pending("M1").is_none());
    }
}
