//! The room panel's forms: `rn:<room>` renames the room, `lm:<room>` sets its user limit. Only
//! the room's owner gets anywhere.

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;

use crate::VoiceRooms;
use crate::actions::{self, Action};
use crate::model::{MAX_LIMIT, Room};

pub const RENAME: &str = "rn";
pub const LIMIT: &str = "lm";

/// The rename form, filled with the room's name as the bot made it.
#[must_use]
pub fn rename_form(room: &Room) -> CreateModal {
    CreateModal::new(format!("{RENAME}:{}", room.channel), "Rename your room").input(
        "New name",
        CreateInputText::short("name").length(1, 100).required(true),
    )
}

/// The limit form, filled with the limit now.
#[must_use]
pub fn limit_form(room: &Room) -> CreateModal {
    let mut input = CreateInputText::short("limit")
        .length(1, 2)
        .required(true)
        .placeholder(format!("0 to {MAX_LIMIT}; 0 is no limit"));
    if let Some(n) = room.limit {
        input = input.value(n.to_string());
    }
    CreateModal::new(
        format!("{LIMIT}:{}", room.channel),
        "Your room's user limit",
    )
    .input("At most this many members", input)
}

fn answer(
    bot: &mut VoiceRooms,
    ctx: &Context,
    form: &ModalInteraction,
    channel: &str,
    action: Action,
) -> Result {
    let room = bot.room(channel).ok_or("This room is gone.")?;
    let said = actions::run(bot, ctx, &form.member().member_id, room, action)?;
    match bot.room(channel) {
        Some(room) => {
            let _ = form.update(super::panel::render(&room, Some(&said)));
        }
        None => {
            let _ = form.reply(CreateReply::from(said).ephemeral(true));
        }
    }
    Ok(())
}

pub fn rename(
    bot: &mut VoiceRooms,
    ctx: &Context,
    form: &ModalInteraction,
    mut args: Args<'_>,
) -> Result {
    let Some(channel) = args.rest() else {
        return Ok(());
    };
    let name = form.value("name").unwrap_or_default().to_owned();
    answer(bot, ctx, form, channel, Action::Rename(name))
}

pub fn limit(
    bot: &mut VoiceRooms,
    ctx: &Context,
    form: &ModalInteraction,
    mut args: Args<'_>,
) -> Result {
    let Some(channel) = args.rest() else {
        return Ok(());
    };
    let n: i64 = form
        .value("limit")
        .unwrap_or_default()
        .trim()
        .parse()
        .map_err(|_| format!("Type a number from 0 to {MAX_LIMIT}."))?;
    answer(
        bot,
        ctx,
        form,
        channel,
        Action::Limit(actions::limit_of(Some(n))),
    )
}
