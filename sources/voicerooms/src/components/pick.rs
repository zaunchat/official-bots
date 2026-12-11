//! The room panel's member pickers: `pi:<room>` invites, `pk:<room>` kicks, `pt:<room>` hands
//! the room over, to the member picked. Only the room's owner gets anywhere.

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;

use super::panel;
use crate::VoiceRooms;
use crate::actions::{self, Action};

pub const INVITE: &str = "pi";
pub const KICK: &str = "pk";
pub const TRANSFER: &str = "pt";

fn pick(
    bot: &mut VoiceRooms,
    ctx: &Context,
    click: &ComponentInteraction,
    mut args: Args<'_>,
    action: fn(Id) -> Action,
) -> Result {
    let Some(channel) = args.rest() else {
        return Ok(());
    };
    let Some(member) = click.values().first().cloned() else {
        return Ok(());
    };
    let room = bot.room(channel).ok_or("This room is gone.")?;
    let said = actions::run(bot, ctx, &click.member().member_id, room, action(member))?;
    panel::redraw(bot, click, channel, &said);
    Ok(())
}

pub fn invite(
    bot: &mut VoiceRooms,
    ctx: &Context,
    click: &ComponentInteraction,
    args: Args<'_>,
) -> Result {
    pick(bot, ctx, click, args, Action::Invite)
}

pub fn kick(
    bot: &mut VoiceRooms,
    ctx: &Context,
    click: &ComponentInteraction,
    args: Args<'_>,
) -> Result {
    pick(bot, ctx, click, args, Action::Kick)
}

pub fn transfer(
    bot: &mut VoiceRooms,
    ctx: &Context,
    click: &ComponentInteraction,
    args: Args<'_>,
) -> Result {
    pick(bot, ctx, click, args, Action::Transfer)
}
