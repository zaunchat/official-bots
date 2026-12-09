//! `/surah al-kahf`: a sura's names, meaning, place and order of revelation and length, from
//! the built-in list (no request). Everyone sees the answer.

use zaun_bot::prelude::*;

use crate::suras::chapters;
use crate::{find, text};

pub const NAME: &str = "surah";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(
        NAME,
        "A sura's names, meaning, place of revelation and length",
    )
    .option(
        CommandOptionBuilder::string("surah", "Its number or name, like 18 or al-kahf")
            .required()
            .length(1, 40)
            .autocomplete(),
    )
    .build()
}

pub fn run(ctx: &Context, command: &CommandData) {
    let query = command.str("surah").unwrap_or_default();
    match find::suras(chapters(), query).first() {
        Some(c) => {
            let _ = ctx.reply(Reply::new().embed(text::sura_embed(c)));
        }
        None => {
            let _ = ctx.reply_ephemeral(format!(
                "I don't know the sura \"{query}\". Try its number (1 to 114) or a \
                 name like al-kahf."
            ));
        }
    }
}

/// The suras whose number or name starts like what is typed, with their meaning and Arabic
/// name.
pub fn autocomplete(option: &str, typed: &str) -> Vec<Choice> {
    if option != "surah" {
        return Vec::new();
    }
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
