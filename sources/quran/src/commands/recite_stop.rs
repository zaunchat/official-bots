//! `/recite-stop`: stops the recitation and leaves the voice channel. For everyone; the answer
//! is shown only to whoever asked.

use zaun_bot::prelude::*;

use crate::QuranBot;

pub const NAME: &str = "recite-stop";

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Stop reciting and leave the voice channel")
}

pub fn run(bot: &mut QuranBot, _: &Context, command: &CommandInteraction) -> Result {
    let text = if bot.stop_reciting() {
        "Stopped."
    } else {
        "I'm not reciting."
    };
    let _ = command.reply(CreateReply::from(text).ephemeral(true));
    Ok(())
}
