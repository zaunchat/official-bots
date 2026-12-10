//! `/search lord of the worlds`: finds ayat by words, in English or Arabic, with quran.com's
//! search, and lists the first ten. Only whoever asked sees the answer.

use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use crate::QuranBot;
use crate::{api, text};

pub const NAME: &str = "search";
/// Search results shown.
const RESULTS: u8 = 10;

pub fn definition() -> SlashCommand {
    SlashCommand::new(NAME, "Find ayat by words, in English or Arabic").option(
        CommandOptionBuilder::string("words", "What to look for")
            .required()
            .length(2, 100),
    )
}

pub fn run(_: &mut QuranBot, ctx: &Context, command: &CommandData) -> HandlerResult {
    let words = command.str("words").unwrap_or_default().trim().to_owned();
    let _ = ctx.defer(true);
    let answer = match api::search(&words, RESULTS) {
        Ok(found) => text::search_results(&words, &found),
        Err(e) => format!("{}.", e.say()),
    };
    let _ = ctx.edit_original(answer);
    Ok(())
}
