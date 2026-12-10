//! The slash commands. Each file holds one command: its definition (`definition`) and what it
//! does (`run`). To add a command, add a file and route it in [`router`] below. The cancel menu
//! (`components/`) is routed here too.

mod remind;
pub mod reminders;

use zaun_bot::framework::Router;

use crate::Reminders;
use crate::components::cancel;

/// Every command the bot offers, in the order the host shows them in the command picker, each
/// with the handler that runs it; then the components on the bot's messages, by `custom_id`.
pub fn router() -> Router<Reminders> {
    Router::new()
        .command(remind::definition(), remind::run)
        .command(reminders::definition(), reminders::run)
        .component(cancel::ID, cancel::run)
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
