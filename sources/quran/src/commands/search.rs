//! `/search lord of the worlds`: finds ayat by words, in English or Arabic, with quran.com's
//! search, and lists the first ten. Only whoever asked sees the answer.

use zaun_bot::prelude::*;

use crate::QuranBot;
use crate::{api, text};

pub const NAME: &str = "search";
/// Search results shown.
const RESULTS: u8 = 10;

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Find ayat by words, in English or Arabic").option(
        CreateCommandOption::string("words", "What to look for")
            .required()
            .length(2, 100),
    )
}

pub fn run(_: &mut QuranBot, _: &Context, command: &CommandInteraction) -> Result {
    let words = command
        .option("words")
        .string()
        .unwrap_or_default()
        .trim()
        .to_owned();
    let _ = command.defer_ephemeral();
    let answer = match api::search(&words, RESULTS) {
        Ok(found) => text::search_results(&words, &found),
        Err(e) => format!("{}.", e.say()),
    };
    let _ = command.edit_reply(answer);
    Ok(())
}
