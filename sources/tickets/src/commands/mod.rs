//! The slash commands, the buttons and the form, routed by the SDK's [`Router`]. Each command
//! file holds one command: its definition (`definition`) and what it does (its handlers). To
//! add a command, add a file and route it below.

mod ticket;
mod tickets;

use zaun_bot::framework::Router;

use crate::Tickets;
use crate::components::{self, ids};

/// Every command the bot offers (the host shows them in the command picker, in this order),
/// and every button and form, by the name before the first `:` of its `custom_id`.
pub fn router() -> Router<Tickets> {
    Router::new()
        .define(tickets::definition())
        .on("tickets setup", tickets::setup)
        .on("tickets panel", tickets::panel)
        .on("tickets show", tickets::show)
        .on(tickets::NAME, tickets::run)
        .autocomplete(tickets::NAME, tickets::autocomplete)
        .define(ticket::definition())
        .on("ticket open", ticket::open)
        .on(ticket::NAME, ticket::run)
        .autocomplete(ticket::NAME, ticket::autocomplete)
        .component(ids::OPEN, components::open::pressed)
        .component(ids::OLD_OPEN, components::open::pressed_old)
        .modal(ids::FORM, components::open::submit)
        .component(ids::CLOSE, components::ask_close)
        .component(ids::CLOSE_YES, components::close)
        .component(ids::CLAIM, components::claim)
        .component(ids::REOPEN, components::reopen)
        .component(ids::TRANSCRIPT, components::transcript)
        .component(ids::DELETE, components::delete)
        .component(ids::OLD_CLAIM, components::old_ticket)
        .component(ids::OLD_CLOSE, components::old_ticket)
}

#[cfg(test)]
mod tests {
    /// The commands as the host sees them, unchanged: names, descriptions, options, order.
    #[test]
    fn the_definitions_stay_as_they_are() {
        let now = format!("{:#?}", super::router().commands());
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/commands/commands.snap");
        if std::env::var_os("UPDATE_SNAPSHOT").is_some() {
            let _ = std::fs::write(path, &now);
        }
        assert_eq!(now, include_str!("commands.snap"));
    }
}
