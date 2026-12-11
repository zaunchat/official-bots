//! The slash command and the router. `/verify` is a folder: its definition (`definition`) and
//! one file per sub-command (`run`). To add one, add it and route it in [`router`].

mod verify;

use zaun_bot::framework::Router;

use crate::Verify;
use crate::components::{answer, code, other, pick, verify as verify_button};

/// Every command the bot offers, each sub-command's handler, the buttons and the form.
pub fn router() -> Router<Verify> {
    Router::new()
        .define(verify::definition())
        .on("verify setup", verify::setup::run)
        .on("verify lock", verify::lock::run)
        .on("verify unlock", verify::unlock::run)
        .on("verify challenge", verify::challenge::run)
        .on("verify question", verify::question::run)
        .on("verify limits", verify::limits::run)
        .on("verify kick", verify::kick::run)
        .on("verify log", verify::log::run)
        .on("verify raid", verify::raid::run)
        .on("verify status", verify::status::run)
        .on("verify panel", verify::panel::run)
        .component(verify_button::NAME, verify_button::run)
        .component(other::NAME, other::run)
        .component(code::NAME, code::run)
        .component(pick::NAME, pick::run)
        .modal(answer::NAME, answer::run)
}

#[cfg(test)]
mod tests {
    /// The definitions the host registers.
    #[test]
    fn definitions_are_unchanged() {
        let now = format!("{:#?}", super::router().commands());
        if std::env::var_os("UPDATE_SNAP").is_some() {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/commands/commands.snap");
            let _ = std::fs::write(path, &now);
        }
        assert_eq!(now, include_str!("commands.snap"));
    }
}
