//! The slash commands and the router. Each command is a file or a folder holding its
//! definition (`definition`) and what it does (`run`, one per sub-command). To add a command,
//! add it and route it in [`router`].

mod giveaway;

use zaun_bot::framework::Router;

use crate::Giveaways;
use crate::components::{enter, leave};

/// Every command the bot offers (the host shows them in the command picker), each sub-command's
/// handler, the suggestions for `/giveaway`'s `id`, and the card's buttons.
pub fn router() -> Router<Giveaways> {
    Router::new()
        .define(giveaway::definition())
        .on("giveaway start", giveaway::start::run)
        .on("giveaway end", giveaway::end::run)
        .on("giveaway reroll", giveaway::reroll::run)
        .on("giveaway cancel", giveaway::cancel::run)
        .on("giveaway list", giveaway::list::run)
        .autocomplete(giveaway::NAME, giveaway::autocomplete)
        .component(enter::NAME, enter::run)
        .component(leave::NAME, leave::run)
}

#[cfg(test)]
mod tests {
    /// The definitions the host registers, exactly as before the port to the framework.
    #[test]
    fn definitions_are_unchanged() {
        let now = format!("{:#?}", super::router().commands());
        assert_eq!(now, include_str!("commands.snap"));
    }
}
