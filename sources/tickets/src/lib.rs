//! Tickets: private support conversations between a member and the staff.
//!
//! Bots can't create channels or change who sees one, so a ticket is not a channel. It is a
//! direct message between the member and the bot, relayed both ways to one staff channel:
//!
//! - A member presses **Open a ticket** on a panel (`/tickets panel`), picks a category and
//!   says why. The bot opens ticket `#0001` in their direct messages and posts its card in the
//!   staff channel.
//! - What the member writes in that direct message is copied to the staff channel. A staff
//!   member answers by *replying* to the card or to a copied message; the answer is copied to
//!   the member. Other messages in the staff channel stay among the staff.
//! - Only the member (and members the staff add) and whoever can see the staff channel read a
//!   ticket. Opens, claims and closes go to a log channel, with the transcript as a text file
//!   when the ticket closes.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state and the [`Bot`] impl, which only hands each call to
//!   a command, a component or an event handler.
//! - `commands/`: one file per slash command, holding its definition and what it does.
//! - `components/`: the buttons and the form, one file per kind (named by its `custom_id`).
//! - `events/`: one file per kind of event the bot reacts to.
//! - `tickets.rs`: what happens to a ticket (opened, claimed, members added or removed,
//!   closed), shared by the commands and the buttons.
//! - `relay.rs`: copying messages between a ticket's members and the staff channel.
//! - `model.rs`: tickets and settings as stored, and the rules, with no host calls, so they
//!   are tested natively.
//! - `store.rs`: what the bot keeps in storage.
//! - `text.rs`: the bot's cards, panels and longer messages.

mod commands;
mod components;
mod events;
pub mod model;
mod relay;
mod store;
mod text;
mod tickets;

use std::collections::{BTreeMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use zaun_bot::prelude::*;

use model::{Settings, Ticket};

/// The bot's state. The host keeps one instance per community.
#[derive(Default)]
pub(crate) struct Tickets {
    /// What the community set up (stored).
    pub settings: Settings,
    /// The open tickets, by number (stored, each under its own key).
    pub open: BTreeMap<u32, Ticket>,
    pub me: Option<String>,
    /// Members told they have no ticket, so it is said once per start.
    pub told: HashSet<String>,
}

impl Tickets {
    /// Whether `channel` is the staff channel.
    pub fn is_staff_channel(&self, channel: &str) -> bool {
        self.settings.staff_channel.as_deref() == Some(channel)
    }

    /// How many open tickets `member` opened.
    pub fn opened_by(&self, member: &str) -> usize {
        self.open.values().filter(|t| t.opener == member).count()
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
        self.settings = store::load(store::SETTINGS).unwrap_or_default();
        self.open = store::load_open();
    }

    fn on_ready(&mut self, _: EventContext, me: Ready) {
        self.me = Some(me.member_id);
    }

    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        commands::all()
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        commands::run(self, &ctx, &command);
    }

    fn on_autocomplete(&mut self, ctx: Context, _: CommandData) -> Vec<Choice> {
        commands::autocomplete(self, &ctx)
    }

    fn on_component(&mut self, ctx: Context, component: ComponentData) {
        components::run(self, &ctx, &component);
    }

    fn on_modal(&mut self, ctx: Context, modal: ModalData) {
        components::submit(self, &ctx, &modal);
    }

    fn on_message_create(&mut self, ctx: EventContext, message: Message, is_dm: bool) {
        if ctx.is_me(&message.author_id) {
            return;
        }
        if is_dm {
            events::direct_message::handle(self, &message);
        } else if self.is_staff_channel(&message.channel_id) {
            events::staff_message::handle(self, &message);
        }
    }

    fn on_message_delete(&mut self, _: EventContext, _channel_id: String, message_id: String) {
        events::message_deleted::handle(self, &message_id);
    }
}

export_bot!(Tickets);
