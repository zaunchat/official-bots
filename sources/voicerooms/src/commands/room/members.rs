//! `/room invite member`, `/room kick member` and `/room transfer member`: who may come in,
//! who is kept out, and who owns the room next.

use zaun_bot::prelude::*;

use super::act;
use crate::VoiceRooms;
use crate::actions::Action;

fn member(command: &CommandInteraction) -> Result<Id> {
    Ok(command.option("member").id()?.to_owned())
}

pub fn invite(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    act(bot, ctx, command, Action::Invite(member(command)?))
}

pub fn kick(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    act(bot, ctx, command, Action::Kick(member(command)?))
}

pub fn transfer(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    act(bot, ctx, command, Action::Transfer(member(command)?))
}
