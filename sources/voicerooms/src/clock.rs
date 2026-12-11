//! The time, and the host's timers behind a seam, so tests set the time and see which timers
//! were armed without a host.

use std::cell::RefCell;
use std::rc::Rc;

use zaun_bot::schedule::{HostTimers, Timers};
use zaun_bot::types::HostError;

#[cfg(test)]
std::thread_local! {
    static NOW: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// The time now, in Unix milliseconds (a test's own time when it set one).
#[must_use]
pub fn now_ms() -> u64 {
    #[cfg(test)]
    if let Some(t) = NOW.with(std::cell::Cell::get) {
        return t;
    }
    zaun_bot::time::now_ms()
}

/// Sets the time [`now_ms`] reads in this test thread.
#[cfg(test)]
pub fn set_now(ms: u64) {
    NOW.with(|n| n.set(Some(ms)));
}

/// The timers a test armed: `(id, ms, tag)`, and the ids cancelled.
#[derive(Debug, Default)]
pub struct Armed {
    next: u64,
    pub armed: Vec<(u64, u64, String)>,
    pub cancelled: Vec<u64>,
}

impl Armed {
    /// The timer last armed with `tag`, if it is still armed: its id and delay.
    #[must_use]
    pub fn find(&self, tag: &str) -> Option<(u64, u64)> {
        self.armed
            .iter()
            .rev()
            .find(|(id, _, t)| t == tag && !self.cancelled.contains(id))
            .map(|(id, ms, _)| (*id, *ms))
    }
}

/// The host's timers, or a recording stand-in (tests).
#[derive(Debug, Clone)]
pub enum Alarms {
    /// The host's (`timers`).
    Host(HostTimers),
    /// Records what was armed; nothing fires on its own.
    Fake(Rc<RefCell<Armed>>),
}

impl Default for Alarms {
    fn default() -> Self {
        Self::Host(HostTimers)
    }
}

impl Timers for Alarms {
    fn after(&self, ms: u64, tag: &str) -> Result<u64, HostError> {
        match self {
            Self::Host(t) => t.after(ms, tag),
            Self::Fake(a) => {
                let mut a = a.borrow_mut();
                a.next += 1;
                let id = a.next;
                a.armed.push((id, ms, tag.to_owned()));
                Ok(id)
            }
        }
    }
    fn every(&self, ms: u64, tag: &str) -> Result<u64, HostError> {
        match self {
            Self::Host(t) => t.every(ms, tag),
            Self::Fake(_) => self.after(ms, tag),
        }
    }
    fn cancel(&self, id: u64) {
        match self {
            Self::Host(t) => t.cancel(id),
            Self::Fake(a) => a.borrow_mut().cancelled.push(id),
        }
    }
}
