//! `/quran`: where the bot's text, translation and audio come from, and what quran.com
//! learns. The answer is shown only to whoever asked.

use zaun_bot::prelude::*;

use crate::text;

pub const NAME: &str = "quran";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(
        NAME,
        "Where this bot's text, translation and audio come from",
    )
    .build()
}

pub fn run(ctx: &Context) {
    let _ = ctx.reply_ephemeral(text::SOURCES);
}
