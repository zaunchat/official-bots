//! `/room panel`: the owner's room, as it is, with buttons to change it (shown only to them).

use zaun_bot::prelude::*;

use crate::components::panel;
use crate::{VoiceRooms, actions};

pub fn run(bot: &mut VoiceRooms, _: &Context, command: &CommandInteraction) -> Result {
    let room = actions::own_room(bot, &command.member().member_id)?;
    let _ = command.reply(panel::render(&room, None).ephemeral(true));
    Ok(())
}
