//! Reminders: `/remind when text` pings you in the same channel later. `/reminders` lists yours
//! and lets you cancel one. Reminders are kept in the bot's storage and re-armed whenever the bot
//! starts, so they survive restarts and updates; one that came due while the bot was stopped is
//! sent as soon as it is back.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state, the [`EventHandler`] impl (start and timers, handed
//!   to an event handler) and the [`Framework`] impl, whose router hands each command and the cancel
//!   menu to its file.
//! - `commands/`: one file per slash command, holding its definition and what it does;
//!   `commands/mod.rs` builds the router.
//! - `components/`: the cancel menu under the `/reminders` list.
//! - `events/`: one file per kind of event the bot reacts to (here, a reminder's timer).
//! - `when.rs`: durations as people type them and as the bot says them, with no host calls,
//!   so they are tested natively.
//! - `store.rs`: the reminders the bot keeps in storage.

mod commands;
mod components;
mod events;
mod store;
pub mod when;

use std::collections::HashMap;

use zaun_bot::framework::{App, Framework, Router};
use zaun_bot::prelude::*;
use zaun_bot::raw::timers;

/// The bot's state. The host keeps one instance per community.
#[derive(Default)]
pub(crate) struct Reminders {
    /// Each waiting reminder's storage key, and the id of the timer armed for it. (Not the
    /// SDK's `Scheduler`: it keeps its own records and timer tags under `~timers:`, and the
    /// reminders already stored under `r:<id>`, with timers tagged so, must keep working.)
    pub armed: HashMap<String, u64>,
}

/// The time now, in Unix seconds.
pub(crate) fn now() -> u64 {
    zaun_bot::time::now_ms() / 1000
}

impl Reminders {
    /// Arms the timer for the reminder stored under `key`, replacing one armed before. The
    /// timer's tag is the key.
    pub fn arm(&mut self, key: &str, due: u64) {
        if let Some(old) = self.armed.remove(key) {
            timers::cancel(old);
        }
        // Overdue (the bot was stopped when it came due): send it in a second.
        let ms = due.saturating_sub(now()).max(1).saturating_mul(1000);
        match timers::after(ms, key) {
            Ok(id) => {
                self.armed.insert(key.to_owned(), id);
            }
            Err(e) => log_info!("reminder {key} not armed: {}", e.code),
        }
    }

    /// Arms a timer for every stored reminder; called when the bot starts.
    pub fn rearm_all(&mut self) {
        for key in store::all_keys() {
            if let Some(r) = store::load(&key) {
                self.arm(&key, r.due);
            }
        }
    }

    /// Cancels the reminder stored under `key`: its timer and its stored record.
    pub fn cancel(&mut self, key: &str) {
        if let Some(id) = self.armed.remove(key) {
            timers::cancel(id);
        }
        store::delete(key);
    }
}

impl EventHandler for Reminders {
    fn start(&mut self, _: &Context, _: &Config) -> Result {
        self.rearm_all();
        Ok(())
    }

    fn timer(&mut self, ctx: &Context, _id: u64, tag: String) -> Result {
        events::timer::handle(self, ctx, &tag);
        Ok(())
    }
}

impl Framework for Reminders {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<Reminders>);
