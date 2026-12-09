//! The bot's notices in the counting channel ("…, the next number is 25"), each deleted again
//! [`NOTICE_MS`] after it is posted, so the channel stays a column of numbers.
//!
//! One timer at a time: it fires when the oldest notice is due, deletes every notice that is
//! due, then waits for the next. The list is stored, so notices posted before a restart are
//! still deleted after it.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use zaun_bot::prelude::*;
use zaun_bot::{messages, timers};

use crate::store;

/// How long a notice stays, in ms.
pub const NOTICE_MS: u64 = 8_000;
/// The tag of the timer that deletes notices.
pub const TIMER_TAG: &str = "delete-notices";
/// At most this many notices wait; past it the oldest is deleted at once.
const MAX_WAITING: usize = 50;

/// A message the bot posted, deleted at `due` (ms).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Notice {
    channel: String,
    message: String,
    due: u64,
}

/// The notices waiting to be deleted.
#[derive(Default)]
pub struct Notices {
    waiting: Vec<Notice>,
    /// Whether the timer is armed.
    armed: bool,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl Notices {
    /// The stored list; deletes what fell due while the bot was stopped.
    pub fn load() -> Self {
        let mut notices = Self {
            waiting: store::load(store::NOTICES),
            armed: false,
        };
        notices.delete_due();
        notices
    }

    /// Posts `text` in `channel`, to be deleted after [`NOTICE_MS`].
    pub fn post(&mut self, channel: &str, text: String) -> Result<(), HostError> {
        let body = Reply::new().content(text).silent().build();
        let message = messages::send(channel, &body, None)?;
        self.waiting.push(Notice {
            channel: channel.to_owned(),
            message,
            due: now().saturating_add(NOTICE_MS),
        });
        if self.waiting.len() > MAX_WAITING {
            let extra = self.waiting.len() - MAX_WAITING;
            for old in self.waiting.drain(..extra) {
                let _ = messages::delete(&old.channel, &old.message);
            }
        }
        let _ = store::save(store::NOTICES, &self.waiting);
        self.arm();
        Ok(())
    }

    /// Deletes the notices that are due (the timer fired), then waits for the next.
    pub fn delete_due(&mut self) {
        self.armed = false;
        let at = now();
        let (due, rest) = self.waiting.drain(..).partition(|n| n.due <= at);
        self.waiting = rest;
        let due: Vec<Notice> = due;
        for notice in &due {
            // Already gone (a moderator deleted it) is fine.
            if let Err(e) = messages::delete(&notice.channel, &notice.message) {
                log_info!("notice not deleted: {}", e.code);
            }
        }
        if !due.is_empty() {
            let _ = store::save(store::NOTICES, &self.waiting);
        }
        self.arm();
    }

    /// Arms the timer for the next notice that is due, unless it is armed.
    fn arm(&mut self) {
        let Some(due) = self.waiting.iter().map(|n| n.due).min() else {
            return;
        };
        if self.armed {
            return;
        }
        match timers::after(due.saturating_sub(now()).max(1), TIMER_TAG) {
            Ok(_) => self.armed = true,
            Err(e) => log_info!("no timer for the notices: {}", e.code),
        }
    }
}
