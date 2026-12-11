//! `/room claim`: a member in a room whose owner has left takes it over. The host tells the
//! bot which voice channel the member is in.

use zaun_bot::prelude::*;

use crate::{VoiceRooms, actions};

pub fn run(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    let member = command.member();
    let said = actions::claim(bot, ctx, &member.member_id, member.voice_channel.as_deref())?;
    let _ = command.reply(CreateReply::from(said).ephemeral(true));
    Ok(())
}
