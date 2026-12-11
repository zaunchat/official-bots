//! `/surah al-kahf`: a sura's names, meaning, place and order of revelation and length, from
//! the built-in list (no request). Everyone sees the answer.

use zaun_bot::prelude::*;

use crate::QuranBot;
use crate::suras::chapters;
use crate::{find, text};

pub const NAME: &str = "surah";

pub fn definition() -> CreateCommand {
    CreateCommand::new(
        NAME,
        "A sura's names, meaning, place of revelation and length",
    )
    .option(
        CreateCommandOption::string("surah", "Its number or name, like 18 or al-kahf")
            .required()
            .length(1, 40)
            .autocomplete(),
    )
}

pub fn run(_: &mut QuranBot, _: &Context, command: &CommandInteraction) -> Result {
    let query = command.option("surah").string().unwrap_or_default();
    let Some(c) = find::suras(chapters(), query).first().copied() else {
        return Err(format!(
            "I don't know the sura \"{query}\". Try its number (1 to 114) or a \
             name like al-kahf."
        )
        .into());
    };
    let _ = command.reply(CreateReply::new().embed(text::sura_embed(c)));
    Ok(())
}

/// The suras whose number or name starts like what is typed, with their meaning and Arabic
/// name.
pub fn autocomplete(
    _: &mut QuranBot,
    _: &Context,
    command: &AutocompleteInteraction,
) -> Vec<Choice> {
    let Some(typed) = super::typed(command, "surah") else {
        return Vec::new();
    };
    find::suras(chapters(), typed)
        .into_iter()
        .take(25)
        .map(|c| {
            text_choice(
                format!(
                    "{}. {} · {} · {}",
                    c.id, c.name_simple, c.translated_name.name, c.name_arabic
                ),
                c.id.to_string(),
            )
        })
        .collect()
}
