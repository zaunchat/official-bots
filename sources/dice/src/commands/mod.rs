//! The slash commands. Each file holds one command: its definition (`definition`) and what it
//! does (`run`). To add a command, add a file and route it in [`router`] below.
//!
//! Also here: the one way a command answers in the channel. A refusal is the handler's `Err`,
//! which the router says only to whoever used the command.

mod choose;
mod flip;
mod number;
mod roll;

use zaun_bot::framework::Router;
use zaun_bot::prelude::*;

use crate::Dice;

/// Every command the bot offers, in the order the host shows them in the command picker, each
/// with the handler that runs it.
pub fn router() -> Router<Dice> {
    Router::new()
        .command(roll::definition(), roll::run)
        .command(flip::definition(), flip::run)
        .command(choose::definition(), choose::run)
        .command(number::definition(), number::run)
}

/// Answers in the channel, for everyone to see.
fn answer(ctx: &Context, text: String) {
    let _ = ctx.reply(Reply::new().content(text));
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    /// The command definitions the bot registers, as they were before the port to the SDK's
    /// framework: names, descriptions, options and permissions must not change. Regenerate
    /// with `UPDATE_SNAPSHOTS=1 cargo test` only for an intended change.
    #[test]
    fn definitions_match_the_snapshot() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/commands/commands.snap");
        let now = format!("{:#?}\n", super::router().commands());
        if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
            std::fs::write(path, &now).unwrap();
        }
        assert_eq!(now, std::fs::read_to_string(path).unwrap());
    }
}
