//! Tickets: private support conversations between a member and the staff, as on Discord's
//! ticket bots.
//!
//! - The staff post a panel (`/tickets panel`) with a button per kind of ticket (Support,
//!   Report, Appeal...). A member presses one and says why; the bot makes a channel for the
//!   ticket (`ticket-0042`) in that kind's category. Only the member, the staff and the bot
//!   see it: the category keeps `@everyone` out and lets the staff in, and the member gets
//!   their own permission override.
//! - The welcome message pings the member and the staff, with Close and Claim. The staff add
//!   or remove members, rename the channel, and claim the ticket.
//! - Closing (after a confirmation) leaves the members reading but no longer writing, renames
//!   the channel `closed-0042`, and offers the staff Reopen, Transcript and Delete. Deleting
//!   files the transcript (a Markdown file) in the log channel, and by direct message to the
//!   opener when the community wants, then deletes the channel.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state and the [`Bot`] impl, which only hands each call to
//!   a command, a component or an event handler.
//! - `commands/`: one file per slash command; `components/`: the buttons and the form.
//! - `events/`: the timer that deletes a channel, and a ticket channel deleted by hand.
//! - `tickets.rs`: what happens to a ticket, with the host, for the commands and the buttons.
//! - `model.rs`: tickets and settings as stored, and the rules (names, staff, overrides, the
//!   steps of a ticket's life); `transcript.rs`: the transcript file; `legacy.rs`: 1.0's data.
//!   None of the three calls the host, so they are tested natively.
//! - `migrate.rs`: the first start after 1.0; `store.rs`: what the bot keeps in storage;
//!   `text.rs`: the bot's panels, messages and log entries.

mod commands;
mod components;
mod events;
pub mod legacy;
mod migrate;
pub mod model;
mod store;
mod text;
mod tickets;
pub mod transcript;

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use zaun_bot::prelude::*;

use model::{Settings, Ticket};

/// The bot's state. The host keeps one instance per community.
#[derive(Default)]
pub(crate) struct Tickets {
    /// What the community set up (stored).
    pub settings: Settings,
    /// The tickets whose channel exists, by number (stored, each under its own key).
    pub tickets: BTreeMap<u32, Ticket>,
    /// The bot's own member id, from `ready`.
    pub me: Option<String>,
}

impl Tickets {
    /// The ticket whose channel is `channel`.
    pub fn by_channel(&self, channel: &str) -> Option<u32> {
        self.tickets
            .values()
            .find(|t| t.channel == channel)
            .map(|t| t.number)
    }

    /// The name of ticket type `key` (its key when it was removed).
    pub fn kind_name(&self, key: &str) -> String {
        self.settings
            .kind(key)
            .map_or_else(|| key.to_owned(), |t| t.name.clone())
    }

    /// Keeps `t` (memory and storage).
    pub fn save(&mut self, t: Ticket) {
        self.tickets.insert(t.number, t.clone());
        store::save_ticket(&t, &self.tickets);
    }
}

/// Now, in ms since the epoch.
pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl Bot for Tickets {
    fn on_start(&mut self, _: &Config) {
        self.settings = store::load(store::CONFIG).unwrap_or_default();
        self.tickets = store::load_tickets();
    }

    fn on_ready(&mut self, _: EventContext, me: Ready) {
        self.me = Some(me.member_id);
        migrate::run(self);
    }

    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        commands::all()
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        commands::run(self, &ctx, &command);
    }

    fn on_autocomplete(&mut self, ctx: Context, command: CommandData) -> Vec<Choice> {
        commands::autocomplete(self, &ctx, &command)
    }

    fn on_component(&mut self, ctx: Context, component: ComponentData) {
        components::run(self, &ctx, &component);
    }

    fn on_modal(&mut self, ctx: Context, modal: ModalData) {
        components::submit(self, &ctx, &modal);
    }

    fn on_timer(&mut self, _id: u64, tag: String) {
        events::timer::handle(self, &tag);
    }

    fn on_channel_delete(&mut self, _: EventContext, channel_id: String) {
        events::channel_deleted::handle(self, &channel_id);
    }
}

export_bot!(Tickets);
