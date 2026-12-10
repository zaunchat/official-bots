//! `/counting status`: the count, the next number, the best and who counted last. For
//! everyone; the answer is shown only to whoever asked.

use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use crate::{Counting, text};

pub const NAME: &str = "counting";

pub fn definition() -> SlashCommand {
    SlashCommand::new(NAME, "The counting game").sub_command(SubCommand::new(
        "status",
        "The current count, the best and who counted last",
    ))
}

pub fn run(bot: &mut Counting, ctx: &Context, _: &CommandData) -> HandlerResult {
    let _ = ctx.reply_ephemeral(text::status(&bot.game));
    Ok(())
}
