//! `/room`: what a room's owner does to it (rename, limit, lock, unlock, hide, show, invite,
//! kick, hand over), `claim` for a room whose owner left, and `panel` for the same as buttons.
//! Offered to everyone; each acts on the room the member owns. Answers are shown only to
//! whoever asked.

pub mod claim;
pub mod members;
pub mod panel;

use zaun_bot::prelude::*;

use crate::VoiceRooms;
use crate::actions::{self, Action};
use crate::model::MAX_LIMIT;

pub const NAME: &str = "room";

fn member_option(what: &str) -> CreateCommandOption {
    CreateCommandOption::user("member", what).required()
}

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Change your voice room")
        .sub_command(
            CreateSubCommand::new("rename", "Give your room a new name").option(
                CreateCommandOption::string("name", "Its new name")
                    .required()
                    .length(1, 100),
            ),
        )
        .sub_command(
            CreateSubCommand::new("limit", "How many members your room takes").option(
                CreateCommandOption::integer("count", "At most this many (0: no limit)")
                    .required()
                    .range(0.0, f64::from(MAX_LIMIT)),
            ),
        )
        .sub_command(CreateSubCommand::new(
            "lock",
            "Only you, those you invite and the staff can join",
        ))
        .sub_command(CreateSubCommand::new(
            "unlock",
            "Anyone who sees it can join",
        ))
        .sub_command(CreateSubCommand::new(
            "hide",
            "Only you, those you invite and the staff see it",
        ))
        .sub_command(CreateSubCommand::new("show", "Everyone sees it again"))
        .sub_command(
            CreateSubCommand::new("invite", "Let a member see and join it, even locked")
                .option(member_option("Who to let in")),
        )
        .sub_command(
            CreateSubCommand::new("kick", "Send a member out and keep them out")
                .option(member_option("Who to send out")),
        )
        .sub_command(
            CreateSubCommand::new("transfer", "Give your room to someone in it")
                .option(member_option("Who gets it")),
        )
        .sub_command(CreateSubCommand::new(
            "claim",
            "Take over the room you're in when its owner has left",
        ))
        .sub_command(CreateSubCommand::new(
            "panel",
            "Buttons to change your room",
        ))
}

/// Does `action` on the invoker's room and answers them.
pub fn act(
    bot: &mut VoiceRooms,
    ctx: &Context,
    command: &CommandInteraction,
    action: Action,
) -> Result {
    let me = command.member().member_id.clone();
    let room = actions::own_room(bot, &me)?;
    let said = actions::run(bot, ctx, &me, room, action)?;
    let _ = command.reply(CreateReply::from(said).ephemeral(true));
    Ok(())
}

pub fn rename(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    let name = command.option("name").string()?.to_owned();
    act(bot, ctx, command, Action::Rename(name))
}

pub fn limit(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    act(
        bot,
        ctx,
        command,
        Action::Limit(actions::limit_of(command.get::<i64>("count"))),
    )
}

pub fn lock(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    act(bot, ctx, command, Action::Lock)
}

pub fn unlock(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    act(bot, ctx, command, Action::Unlock)
}

pub fn hide(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    act(bot, ctx, command, Action::Hide)
}

pub fn show(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    act(bot, ctx, command, Action::Show)
}
