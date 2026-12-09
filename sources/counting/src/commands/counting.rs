//! `/counting status`: the count, the next number, the best and who counted last. For
//! everyone; the answer is shown only to whoever asked.

use zaun_bot::prelude::*;

use crate::{Counting, text};

pub const NAME: &str = "counting";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "The counting game")
        .sub_command(SubCommand::new(
            "status",
            "The current count, the best and who counted last",
        ))
        .build()
}

pub fn run(bot: &Counting, ctx: &Context) {
    let _ = ctx.reply_ephemeral(Reply::new().content(text::status(&bot.game)));
}
