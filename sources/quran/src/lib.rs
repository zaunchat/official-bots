//! Quran: `/ayah 2:255` shows an aya in Arabic with Pickthall's English, `/surah` a sura's
//! names and facts, `/search` finds ayat by words, `/random` picks one, `/quran-daily` posts
//! one a day in a channel, and `/recite` recites in the voice channel you are in.
//!
//! The text, the translation, search and the recitations come from quran.com
//! (`api.quran.com`, and its audio hosts `verses.quran.com` and `mirrors.quranicaudio.com`):
//! the bot's `network` grant names those three hosts and nothing else. The list of the 114
//! suras (names and lengths) is built in, so `/surah` and reading a reference need no request.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state, the [`EventHandler`] impl, which hands each event and timer
//!   to its handler, and the [`Framework`] impl, whose router (`commands/mod.rs`) sends each
//!   command and its autocomplete to its own handler.
//! - `commands/`: one file per slash command, holding its definition, what it does and its
//!   autocomplete.
//! - `events/`: the daily aya's timer, and the voice channel during a recitation.
//! - `api.rs`: the quran.com client, the only code that reaches the network.
//! - `find.rs`: reading a sura's name or an aya reference; `suras.rs`: the built-in suras.
//! - `recite.rs`: turning a recitation's MP3 into Opus; `recital.rs`: a recitation in
//!   progress, fed into the voice channel.
//! - `daily.rs`: the daily aya's settings, and which aya each day gets.
//! - `store.rs`: what the bot keeps in storage.
//! - `text.rs`: the embeds and the bot's longer messages.
//!
//! The tests sit beside the code they test (`api.rs`'s on the API's shapes, not the network)
//! and run natively with `cargo test`.

pub mod api;
mod commands;
mod daily;
mod events;
pub mod find;
mod recital;
pub mod recite;
mod store;
mod suras;
mod text;

use zaun_bot::framework::{App, Framework, Router};
use zaun_bot::prelude::*;
use zaun_bot::voice::VoiceEvent;

use daily::Daily;
use recital::Recital;

/// The bot's state. The host keeps one instance per community.
#[derive(Default)]
pub(crate) struct QuranBot {
    /// Where and when the daily aya is posted (stored).
    pub daily: Daily,
    /// The daily aya's timer, while one is set.
    pub timer: Option<u64>,
    /// The recitation in progress, if any.
    pub recital: Option<Recital>,
}

impl QuranBot {
    /// Saves the daily aya's settings; called after every change to them.
    ///
    /// # Errors
    /// Why they were not saved.
    pub fn save(&self) -> Result<(), String> {
        store::save_daily(&self.daily)
    }

    /// Stops the recitation, if there is one, and leaves the voice channel. Whether there was
    /// one.
    pub fn stop_reciting(&mut self) -> bool {
        if self.recital.take().is_some() {
            zaun_bot::Audio::close(false);
            Voice::leave();
            true
        } else {
            false
        }
    }
}

impl EventHandler for QuranBot {
    fn start(&mut self, _: &Context, _: &Config) -> Result {
        self.daily = store::load_daily();
        Ok(())
    }

    /// The commands themselves come from the router ([`App`] lists them first).
    fn commands(&mut self, _: &Config) -> Vec<CreateCommand> {
        // Timers do not survive a restart: set the next daily one again.
        events::timer::tick(self);
        Vec::new()
    }

    fn timer(&mut self, _: &Context, _id: u64, tag: String) -> Result {
        events::timer::handle(self, &tag);
        Ok(())
    }

    fn voice_event(&mut self, _: &Context, event: VoiceEvent) -> Result {
        events::voice::handle(self, event);
        Ok(())
    }
}

impl Framework for QuranBot {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<QuranBot>);
