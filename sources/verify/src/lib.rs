//! Verification: new members pass a check before they get the community's Verified role. The
//! staff set it up with `/verify setup`, which makes (or picks) the role and posts a panel;
//! `/verify lock` keeps chosen channels to verified members. The check is the staff's choice:
//! a button press, a code in a picture the bot draws, picking the named picture, or answering
//! a question. **Another kind of challenge** on the panel always gives one without a picture.
//! Tries are limited, with a cooldown; members still unverified after a while can be kicked;
//! the staff log says what happened. When many members join at once the bot counts it as a
//! raid and asks everyone for the picture code for a while.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state, its [`EventHandler`] impl (start, members, timers)
//!   and its [`Framework`] impl, whose router (`commands::router`) hands each command, button
//!   and form to its handler.
//! - `commands/`: `/verify`, one file per sub-command, and the router.
//! - `components/`: the panel's buttons, the challenges' buttons and the answer form.
//! - `events/`: joins, leaves and timers.
//! - `verifying.rs`: starting a challenge, judging an answer, giving the role.
//! - `challenge.rs`, `captcha.rs`, `png.rs`, `raid.rs`, `settings.rs`: the rules, the picture
//!   and its PNG, raid counting and the settings, with no host calls, tested natively.
//! - `staff_log.rs`, `text.rs`: the staff log and the longer messages.
//! - `store.rs`: what the bot keeps in storage; `clock.rs`, `upload.rs`: the time and the one
//!   raw host call, both stood in for by tests.

pub mod captcha;
pub mod challenge;
pub mod clock;
mod commands;
mod components;
mod events;
pub mod png;
pub mod raid;
pub mod settings;
mod staff_log;
pub mod store;
mod text;
mod upload;
mod verifying;

use zaun_bot::Scheduler;
use zaun_bot::framework::{App, Framework, Router};
use zaun_bot::prelude::*;
use zaun_bot::schedule::HostTimers;

use crate::store::{Backing, Clockwork, Db};

/// The bot's state. The host keeps one instance per community; settings, open challenges,
/// tries and timers are in storage, the recent joins in memory.
pub struct Verify {
    /// Storage.
    pub db: Db,
    /// Kicks of unverified members and the cleanup, kept across restarts.
    pub timers: Scheduler<Backing, Clockwork>,
    /// Joins of the last minutes, for raid detection.
    pub joins: raid::Joins,
    /// Codes, pictures and picks.
    pub rng: Rng,
}

impl Default for Verify {
    fn default() -> Self {
        Self::with(Backing::default(), Clockwork::Host(HostTimers), Rng::new())
    }
}

impl Verify {
    /// Over this storage and these timers (tests give memory and a fake clock).
    #[must_use]
    pub fn with(backing: Backing, clock: Clockwork, rng: Rng) -> Self {
        let db = Db::new(backing);
        Self {
            timers: db.scheduler(clock),
            db,
            joins: raid::Joins::default(),
            rng,
        }
    }

    /// Whether the community is under a raid now, by the bot's count.
    #[must_use]
    pub fn raid_on(&self) -> bool {
        self.db.raid().until > clock::now_ms()
    }
}

impl EventHandler for Verify {
    fn start(&mut self, ctx: &Context, _: &Config) -> Result {
        events::timer::start(self, ctx);
        Ok(())
    }

    fn member_add(&mut self, ctx: &Context, member: Member) -> Result {
        events::member_joined::handle(self, ctx, &member);
        Ok(())
    }

    fn member_remove(&mut self, ctx: &Context, member_id: Id) -> Result {
        events::member_left::handle(self, ctx, &member_id);
        Ok(())
    }

    fn timer(&mut self, ctx: &Context, id: u64, tag: String) -> Result {
        events::timer::handle(self, ctx, id, &tag);
        Ok(())
    }
}

impl Framework for Verify {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<Verify>);

#[cfg(test)]
pub(crate) mod testkit;
