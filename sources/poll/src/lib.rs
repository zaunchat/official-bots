//! Poll: `/poll` posts a question with up to ten options as buttons. Each member has one vote,
//! which it can move or take back; counts update in place. The person who asked closes it,
//! which shows the final result. Open polls are kept in the bot's storage, so they survive
//! restarts and updates; a closed poll's data is deleted.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot, and the [`Framework`] impl, which routes the command and
//!   the buttons to their handlers (`zaun_bot::framework`).
//! - `commands/`: one file per slash command, holding its definition and its handler; `mod.rs`
//!   builds the router.
//! - `components/`: one file per kind of button (vote, close), named by its `custom_id`.
//! - `model.rs`: a poll and its votes, with no host calls, so it is tested natively.
//! - `render.rs`: how a poll looks in the channel: its embed and buttons.
//! - `store.rs`: what the bot keeps in storage.

mod commands;
mod components;
pub mod model;
mod render;
mod store;

use zaun_bot::framework::{App, Framework, Router};
use zaun_bot::prelude::*;

/// The bot. Everything it knows about a poll is in storage, so it has no state.
#[derive(Default)]
pub(crate) struct PollBot;

/// No events or timers: every interaction goes through the router.
impl EventHandler for PollBot {}

impl Framework for PollBot {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<PollBot>);
