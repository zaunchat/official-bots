//! `/quran`: where the bot's text, translation and audio come from, and what quran.com
//! learns. The answer is shown only to whoever asked.

use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use crate::QuranBot;
use crate::text;

pub const NAME: &str = "quran";

pub fn definition() -> SlashCommand {
    SlashCommand::new(
        NAME,
        "Where this bot's text, translation and audio come from",
    )
}

pub fn run(_: &mut QuranBot, ctx: &Context, _: &CommandData) -> HandlerResult {
    let _ = ctx.reply_ephemeral(text::SOURCES);
    Ok(())
}
