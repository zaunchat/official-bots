//! `/random`: a random aya from quran.com, in Arabic with Pickthall's English (or one of the
//! two). Everyone sees the answer.

use zaun_bot::prelude::*;

use crate::suras::chapter;
use crate::{api, text};

pub const NAME: &str = "random";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "A random aya")
        .option(super::show_option())
        .build()
}

pub fn run(ctx: &Context, command: &CommandData) {
    let _ = ctx.defer(false);
    let answer = match api::random() {
        Ok(v) => match chapter(v.sura()) {
            Some(c) => Reply::new().embed(text::ayat_embed(c, &[v], super::show(command))),
            None => Reply::new().content("quran.com sent an aya I couldn't place."),
        },
        Err(e) => Reply::new().content(format!("{}.", e.say())),
    };
    let _ = ctx.edit_original(answer);
}
