//! The room panel's buttons (`p:<what>:<room>`): lock or unlock, hide or show, and the forms
//! to rename it or set its limit. Each press changes the room and redraws the panel with what
//! happened. Only the room's owner gets anywhere.

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;
use zaun_bot::types::EntityKind;

use super::{forms, pick};
use crate::VoiceRooms;
use crate::actions::{self, Action};
use crate::model::Room;

/// The buttons' name, before the first `:` of their `custom_id`.
pub const NAME: &str = "p";

fn id(what: &str, room: &str) -> String {
    format!("{NAME}:{what}:{room}")
}

/// The panel for `room`, with `said` (what the last press did) above it.
#[must_use]
pub fn render(room: &Room, said: Option<&str>) -> CreateReply {
    let r = &room.channel;
    let mut embed = CreateEmbed::new()
        .title("Your voice room")
        .description(crate::text::panel(room));
    if let Some(said) = said {
        embed = embed.footer(said);
    }
    let (lock, lock_label, lock_emoji) = if room.locked {
        ("unlock", "Unlock", "🔓")
    } else {
        ("lock", "Lock", "🔒")
    };
    let (hide, hide_label, hide_emoji) = if room.hidden {
        ("show", "Show", "👀")
    } else {
        ("hide", "Hide", "🙈")
    };
    let picker = |name: &str, placeholder: &str| {
        CreateActionRow::select(
            CreateSelectMenu::entities(EntityKind::User, format!("{name}:{r}"))
                .placeholder(placeholder)
                .range(1, 1),
        )
    };
    CreateReply::new()
        .embed(embed)
        .row(CreateActionRow::buttons([
            CreateButton::secondary(id(lock, r), lock_label).emoji(lock_emoji),
            CreateButton::secondary(id(hide, r), hide_label).emoji(hide_emoji),
            CreateButton::secondary(id("rename", r), "Rename").emoji("✏️"),
            CreateButton::secondary(id("limit", r), "Limit").emoji("👥"),
        ]))
        .row(picker(pick::INVITE, "Invite someone"))
        .row(picker(pick::KICK, "Kick someone out"))
        .row(picker(pick::TRANSFER, "Give the room to someone in it"))
}

pub fn run(
    bot: &mut VoiceRooms,
    ctx: &Context,
    click: &ComponentInteraction,
    mut args: Args<'_>,
) -> Result {
    let (Some(what), Some(channel)) = (args.next(), args.rest()) else {
        return Ok(());
    };
    let room = bot.room(channel).ok_or("This room is gone.")?;
    let me = click.member().member_id.clone();
    if room.owner != me {
        return Err(crate::text::not_owner(&room.owner).into());
    }
    let action = match what {
        "lock" => Action::Lock,
        "unlock" => Action::Unlock,
        "hide" => Action::Hide,
        "show" => Action::Show,
        "rename" => {
            click.show_modal(forms::rename_form(&room))?;
            return Ok(());
        }
        "limit" => {
            click.show_modal(forms::limit_form(&room))?;
            return Ok(());
        }
        _ => return Ok(()),
    };
    let said = actions::run(bot, ctx, &me, room, action)?;
    redraw(bot, click, channel, &said);
    Ok(())
}

/// Redraws the panel of `channel` with `said` on it.
pub fn redraw(bot: &mut VoiceRooms, click: &ComponentInteraction, channel: &str, said: &str) {
    if let Some(room) = bot.room(channel) {
        let _ = click.update(render(&room, Some(said)));
    }
}
