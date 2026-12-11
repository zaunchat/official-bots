//! The slash commands. Each file holds one command: its definition (`definition`) and what it
//! does (`run`). To add a command, add a file and route it in `router` below.
//!
//! The permission each command asks for (`needs`) decides who is offered it at first; the
//! owner can change that.

mod ban;
mod clearwarns;
mod kick;
mod mod_settings;
mod purge;
mod timeout;
mod unban;
mod untimeout;
mod warn;
mod warnings;

use zaun_bot::framework::{BotError, Router};
use zaun_bot::prelude::*;
use zaun_bot::types::HostError;

use crate::{Moderation, settings};

/// Every command the bot offers, in the order the host shows them, each to its handler.
pub fn router() -> Router<Moderation> {
    Router::new()
        .command(warn::definition(), warn::run)
        .command(warnings::definition(), warnings::run)
        .command(clearwarns::definition(), clearwarns::run)
        .command(timeout::definition(), timeout::run)
        .command(untimeout::definition(), untimeout::run)
        .command(kick::definition(), kick::run)
        .command(ban::definition(), ban::run)
        .command(unban::definition(), unban::run)
        .autocomplete(unban::NAME, |_, _, command| unban::autocomplete(command))
        .command(purge::definition(), purge::run)
        .command(mod_settings::definition(), mod_settings::run)
}

/// The required `member` option of the commands that act on a member.
fn member_option(what: &str) -> CreateCommandOption {
    CreateCommandOption::user("member", what).required()
}

/// The `reason` option, up to the host's 512 characters.
fn reason_option(what: &str) -> CreateCommandOption {
    CreateCommandOption::string("reason", what).length(1, 512)
}

/// The reason the moderator gave, trimmed (none when empty).
///
/// # Errors
/// Why it can't be used, for the moderator.
fn reason(command: &CommandInteraction) -> Result<Option<String>, BotError> {
    settings::check_reason(command.option("reason").string().ok())
        .map_err(|why| format!("I can't use that reason: {why}.").into())
}

/// Answers the moderator, privately.
fn tell(
    command: &CommandInteraction,
    text: impl Into<CreateReply>,
) -> core::result::Result<Option<Id>, HostError> {
    command.reply(text.into().ephemeral(true))
}

/// A message for the bot's log when a save fails, and the moderator's answer.
fn not_saved(what: &str, code: &str, answer: &str) -> BotError {
    log_info!("{what} not saved: {code}");
    BotError::user(answer)
}

#[cfg(test)]
mod tests {
    /// The definitions the host registers, exactly as before (names, descriptions, options,
    /// permissions, order). `commands.snap` was written from the bot before it moved to the
    /// framework.
    #[test]
    fn definitions_unchanged() {
        let now = format!("{:#?}\n", super::router().commands());
        if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
            let _ = std::fs::write(
                concat!(env!("CARGO_MANIFEST_DIR"), "/src/commands/commands.snap"),
                &now,
            );
        }
        assert_eq!(now, include_str!("commands.snap"));
    }
}
