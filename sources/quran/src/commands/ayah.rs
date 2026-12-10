//! `/ayah 2:255`: shows an aya, or up to ten ayat of one sura, in Arabic with Pickthall's
//! English (or one of the two). Everyone sees the answer.

use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use crate::QuranBot;
use crate::suras::{chapter, chapters};
use crate::{api, find, text};

pub const NAME: &str = "ayah";

pub fn definition() -> SlashCommand {
    SlashCommand::new(NAME, "An aya in Arabic, with an English translation")
        .option(
            CommandOptionBuilder::string(
                "reference",
                "Like 2:255, 1:1-7 or al-baqara 255 (up to 10 ayat)",
            )
            .required()
            .length(1, 60)
            .autocomplete(),
        )
        .option(super::show_option())
}

pub fn run(_: &mut QuranBot, ctx: &Context, command: &CommandData) -> HandlerResult {
    let r = find::reference(chapters(), command.str("reference").unwrap_or_default())
        .map_err(|why| format!("I couldn't find that: {why}."))?;
    let Some(c) = chapter(r.sura) else {
        return Ok(());
    };
    let _ = ctx.defer(false);
    let answer = match api::verses(r.sura, r.from, r.to) {
        Ok(v) => Reply::new().embed(text::ayat_embed(c, &v, super::show(command))),
        Err(e) => Reply::new().content(format!("{}.", e.say())),
    };
    let _ = ctx.edit_original(answer);
    Ok(())
}

/// Typing a sura's name in `reference` suggests its first aya.
pub fn autocomplete(_: &mut QuranBot, _: &Context, command: &CommandData) -> Vec<Choice> {
    super::typed(command, "reference").map_or_else(Vec::new, |t| super::sura_choices(t, false))
}
