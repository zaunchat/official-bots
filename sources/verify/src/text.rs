//! The bot's longer messages, apart from the logic.

use zaun_bot::prelude::*;

use crate::settings::Settings;

pub const NOT_SET_UP: &str = "Verification isn't set up yet. Ask the staff to run `/verify setup`.";
pub const ALREADY: &str = "You're already verified. Welcome!";
pub const VERIFIED: &str = "✅ You're verified. Welcome in!";
pub const NOT_SAVED: &str = "I can't keep your challenge right now (my storage is full or not \
                             granted). Tell the staff.";

/// The words over a picture: for member `id`, who has `minutes` to answer.
#[must_use]
pub fn captcha_prompt(id: &str, minutes: u32) -> String {
    format!(
        "{}, type the code in this picture with **Enter the code** (letters and digits, \
         capitals or not) within {minutes} {}. Can't read it? Press **Can't read it? Another \
         challenge**.",
        mention::member(id),
        if minutes == 1 { "minute" } else { "minutes" }
    )
}

/// The panel: what to do, and the two buttons.
#[must_use]
pub fn panel() -> CreateMessage {
    let embed = CreateEmbed::new()
        .title("Welcome! Verify to join in")
        .description(
            "Press **Verify** to get the rest of the community. It takes a few seconds.\n\n\
             If you use a screen reader or can't read pictures, press **Another kind of \
             challenge**: it never uses a picture.",
        )
        .color(crate::staff_log::GOOD);
    CreateMessage::new()
        .embed(embed)
        .row(CreateActionRow::buttons([
            CreateButton::success(crate::components::verify::NAME, "Verify").emoji("✅"),
            CreateButton::secondary(crate::components::other::NAME, "Another kind of challenge"),
        ]))
}

/// After setup: what was done and how to keep channels for verified members.
#[must_use]
pub fn set_up(role: &str, channel: &str, created: bool, s: &Settings) -> String {
    let made = if created { "I made" } else { "I'll give" };
    format!(
        "Verification is on. {made} {} for members who pass; the panel is in {}. New members \
         get {}.\n\n\
         **Keep channels for verified members:** run `/verify lock channel:` on each one. I \
         hide it from `@everyone` and let {} see and write there (and keep my own access). \
         `/verify unlock` undoes it. Leave the panel's channel open to everyone.\n\
         Other settings: `/verify challenge`, `question`, `limits`, `kick`, `log`, `raid`, \
         `status`.",
        mention::role(role),
        mention::channel(channel),
        s.challenge.describe(),
        mention::role(role),
    )
}
