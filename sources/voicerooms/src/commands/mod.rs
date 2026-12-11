//! The slash commands and the router. `/voicerooms` (one file per part in `voicerooms/`) is
//! for the staff; `/room` (in `room/`) is for each room's owner. To add a command, add it and
//! route it in [`router`].

mod room;
mod voicerooms;

use zaun_bot::framework::Router;

use crate::VoiceRooms;
use crate::components::{forms, panel, pick};

/// Every command the bot offers, each sub-command's handler, and the panel's buttons, member
/// pickers and forms.
pub fn router() -> Router<VoiceRooms> {
    Router::new()
        .define(voicerooms::definition())
        .on("voicerooms hub-add", voicerooms::hub::add)
        .on("voicerooms hub-remove", voicerooms::hub::remove)
        .on("voicerooms settings", voicerooms::settings::run)
        .on("voicerooms status", voicerooms::status::run)
        .on("voicerooms check", voicerooms::status::check)
        .define(room::definition())
        .on("room rename", room::rename)
        .on("room limit", room::limit)
        .on("room lock", room::lock)
        .on("room unlock", room::unlock)
        .on("room hide", room::hide)
        .on("room show", room::show)
        .on("room invite", room::members::invite)
        .on("room kick", room::members::kick)
        .on("room transfer", room::members::transfer)
        .on("room claim", room::claim::run)
        .on("room panel", room::panel::run)
        .component(panel::NAME, panel::run)
        .component(pick::INVITE, pick::invite)
        .component(pick::KICK, pick::kick)
        .component(pick::TRANSFER, pick::transfer)
        .modal(forms::RENAME, forms::rename)
        .modal(forms::LIMIT, forms::limit)
}

#[cfg(test)]
mod tests {
    /// The definitions the host registers. A change here is a change members see: update
    /// `commands.snap` on purpose.
    #[test]
    fn definitions_are_unchanged() {
        let now = format!("{:#?}", super::router().commands());
        assert_eq!(now, include_str!("commands.snap"));
    }
}
