//! Dice: `/roll`, `/flip`, `/choose` and `/number`. Needs no permission beyond answering the
//! command it is given, and stores nothing.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot, and its [`Framework`] impl, which hands each command to
//!   its file through the router.
//! - `commands/`: one file per slash command, holding its definition and what it does;
//!   `commands/mod.rs` builds the router.
//! - `roll.rs`: dice notation, with no host calls, so it is tested natively. Random numbers,
//!   picks and ranges come from the SDK's [`Rng`].

mod commands;
pub mod roll;

use zaun_bot::framework::{App, Framework, Router};
use zaun_bot::prelude::*;

/// The bot. It keeps nothing between commands, so it has no state.
#[derive(Default)]
pub(crate) struct Dice;

/// Dice reacts to nothing but its commands, which the router answers.
impl EventHandler for Dice {}

impl Framework for Dice {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<Dice>);
