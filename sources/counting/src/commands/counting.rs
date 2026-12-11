//! `/counting status`: the count, the next number, the best and who counted last. For
//! everyone; the answer is shown only to whoever asked.

use zaun_bot::prelude::*;

use crate::{Counting, text};

pub const NAME: &str = "counting";

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "The counting game").sub_command(CreateSubCommand::new(
        "status",
        "The current count, the best and who counted last",
    ))
}

pub fn run(bot: &mut Counting, _: &Context, cmd: &CommandInteraction) -> Result {
    let _ = cmd.reply(CreateReply::from(text::status(&bot.game)).ephemeral(true));
    Ok(())
}
