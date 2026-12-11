//! `/untimeout`: lifts a member's timeout early. The mod log records it.

use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;

use super::{member_option, reason, reason_option, tell};
use crate::modlog::{self, GREEN, entry, reason_line};
use crate::text::refused;
use crate::{Moderation, members};

pub const NAME: &str = "untimeout";

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Lift a member's timeout")
        .needs(Permissions::TIMEOUT_MEMBERS)
        .option(member_option("Whose timeout"))
        .option(reason_option("Why"))
}

pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandInteraction) -> Result {
    let target = members::target(bot, ctx, command)?;
    let reason = reason(command)?;
    target
        .timeout(None, reason.as_deref())
        .map_err(|e| refused("lift their timeout", &e, "Timeout members"))?;
    bot.timed_out.insert(target.member_id.clone(), now_ms());
    modlog::post(
        bot,
        entry(
            "Timeout lifted",
            GREEN,
            &[
                ("Member", mention::member(&target.member_id)),
                ("Moderator", mention::member(&command.member().member_id)),
                ("Reason", reason_line(reason.as_deref())),
            ],
        ),
    );
    let _ = tell(
        command,
        format!("{} is no longer timed out.", target.display_name),
    );
    Ok(())
}
