//! `/recite-stop`: stops the recitation and leaves the voice channel. For everyone; the answer
//! is shown only to whoever asked.

use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use crate::QuranBot;

pub const NAME: &str = "recite-stop";

pub fn definition() -> SlashCommand {
    SlashCommand::new(NAME, "Stop reciting and leave the voice channel")
}

pub fn run(bot: &mut QuranBot, ctx: &Context, _: &CommandData) -> HandlerResult {
    let text = if bot.stop_reciting() {
        "Stopped."
    } else {
        "I'm not reciting."
    };
    let _ = ctx.reply_ephemeral(text);
    Ok(())
}
