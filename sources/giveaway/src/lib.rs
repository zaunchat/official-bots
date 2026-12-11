//! Giveaway: `/giveaway start` posts a card with a prize, a deadline, how many win and an
//! **Enter** button. Members enter (and leave) with the button; the card shows the count. At
//! the deadline the bot draws the winners at random among those who entered, shows them on
//! the card and announces them in the channel. Those who manage the community also end one
//! early, reroll, cancel and list them. Giveaways are kept in the bot's storage and their
//! timers re-armed whenever the bot starts, so they survive restarts and updates.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state, its [`EventHandler`] impl (start and timers) and its
//!   [`Framework`] impl, whose router (`commands::router`) hands each command, suggestion and
//!   button to its handler.
//! - `commands/`: the `/giveaway` command, one file per sub-command, and the router.
//! - `components/`: the **Enter** and **Leave giveaway** buttons.
//! - `events/`: the timers (a giveaway's end, a card's update).
//! - `lifecycle.rs`: ending, rerolling and cancelling, with the host calls they make.
//! - `model.rs`, `draw.rs`, `duration.rs`: a giveaway and its rules, the random draw (with the
//!   SDK's [`Rng`]), and durations, with no host calls, so they are tested natively.
//! - `render.rs`: the card and the messages.
//! - `store.rs`: what the bot keeps in storage.

mod commands;
mod components;
pub mod draw;
pub mod duration;
mod events;
mod lifecycle;
pub mod model;
mod render;
mod store;

use std::collections::HashMap;

use zaun_bot::framework::{App, Framework, Router};
use zaun_bot::prelude::*;
/// The time now, in Unix milliseconds.
pub(crate) use zaun_bot::time::now_ms;

/// The bot's state. The host keeps one instance per community; everything about the
/// giveaways themselves is in storage.
#[derive(Default)]
pub(crate) struct Giveaways {
    /// Each running giveaway's end timer, by number.
    pub ends: HashMap<u32, u64>,
    /// Each card's last edit and the timer of the next one, by number.
    pub cards: HashMap<u32, Card>,
}

/// When a card was last edited, so entries update it at most every few seconds.
#[derive(Default)]
pub(crate) struct Card {
    /// The last edit, Unix milliseconds.
    pub last_ms: Option<u64>,
    /// The timer of an edit on its way.
    pub timer: Option<u64>,
}

/// The time now, in Unix seconds.
pub(crate) fn now() -> u64 {
    now_ms() / 1000
}

impl EventHandler for Giveaways {
    fn start(&mut self, _: &Context, _: &Config) -> Result {
        lifecycle::start(self);
        Ok(())
    }

    fn timer(&mut self, _: &Context, _id: u64, tag: String) -> Result {
        events::timer::handle(self, &tag);
        Ok(())
    }
}

impl Framework for Giveaways {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<Giveaways>);
