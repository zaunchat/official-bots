//! `/quran`: where the bot's text, translation and audio come from, and what quran.com
//! learns. The answer is shown only to whoever asked.

use zaun_bot::prelude::*;

use crate::QuranBot;
use crate::text;

pub const NAME: &str = "quran";

pub fn definition() -> CreateCommand {
    CreateCommand::new(
        NAME,
        "Where this bot's text, translation and audio come from",
    )
}

pub fn run(_: &mut QuranBot, _: &Context, command: &CommandInteraction) -> Result {
    let _ = command.reply(CreateReply::from(text::SOURCES).ephemeral(true));
    Ok(())
}
