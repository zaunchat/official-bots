//! `/ayah 2:255`: shows an aya, or up to ten ayat of one sura, in Arabic with Pickthall's
//! English (or one of the two). Everyone sees the answer.

use zaun_bot::prelude::*;

use crate::suras::{chapter, chapters};
use crate::{api, find, text};

pub const NAME: &str = "ayah";

pub fn definition() -> ApplicationCommand {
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
        .build()
}

pub fn run(ctx: &Context, command: &CommandData) {
    let r = match find::reference(chapters(), command.str("reference").unwrap_or_default()) {
        Ok(r) => r,
        Err(why) => {
            let _ = ctx.reply_ephemeral(format!("I couldn't find that: {why}."));
            return;
        }
    };
    let Some(c) = chapter(r.sura) else { return };
    let _ = ctx.defer(false);
    let answer = match api::verses(r.sura, r.from, r.to) {
        Ok(v) => Reply::new().embed(text::ayat_embed(c, &v, super::show(command))),
        Err(e) => Reply::new().content(format!("{}.", e.say())),
    };
    let _ = ctx.edit_original(answer);
}

/// Typing a sura's name in `reference` suggests its first aya.
pub fn autocomplete(option: &str, typed: &str) -> Vec<Choice> {
    if option != "reference" {
        return Vec::new();
    }
    super::sura_choices(typed, false)
}
