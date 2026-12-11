//! `/random`: a random aya from quran.com, in Arabic with Pickthall's English (or one of the
//! two). Everyone sees the answer.

use zaun_bot::prelude::*;

use crate::QuranBot;
use crate::suras::chapter;
use crate::{api, text};

pub const NAME: &str = "random";

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "A random aya").option(super::show_option())
}

pub fn run(_: &mut QuranBot, _: &Context, command: &CommandInteraction) -> Result {
    let _ = command.defer();
    let answer = match api::random() {
        Ok(v) => match chapter(v.sura()) {
            Some(c) => CreateReply::new().embed(text::ayat_embed(c, &[v], super::show(command))),
            None => CreateReply::new().content("quran.com sent an aya I couldn't place."),
        },
        Err(e) => CreateReply::new().content(format!("{}.", e.say())),
    };
    let _ = command.edit_reply(answer);
    Ok(())
}
