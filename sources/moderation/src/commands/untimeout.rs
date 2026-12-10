//! `/untimeout`: lifts a member's timeout early. The mod log records it.

use zaun_bot::community;
use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;

use super::{member_option, reason, reason_option};
use crate::modlog::{self, GREEN, entry, reason_line};
use crate::text::refused;
use crate::{Moderation, members};

pub const NAME: &str = "untimeout";

pub fn definition() -> SlashCommand {
    SlashCommand::new(NAME, "Lift a member's timeout")
        .needs(Permissions::TIMEOUT_MEMBERS)
        .option(member_option("Whose timeout"))
        .option(reason_option("Why"))
}

pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandData) -> HandlerResult {
    let target = members::target(bot, ctx, command)?;
    let reason = reason(command)?;
    community::timeout(&target.member_id, None, reason.as_deref())
        .map_err(|e| refused("lift their timeout", &e, "Timeout members"))?;
    bot.timed_out.insert(target.member_id.clone(), now_ms());
    modlog::post(
        bot,
        entry(
            "Timeout lifted",
            GREEN,
            &[
                ("Member", mention::member(&target.member_id)),
                ("Moderator", mention::member(&ctx.member.member_id)),
                ("Reason", reason_line(reason.as_deref())),
            ],
        ),
    );
    let _ = ctx.reply_ephemeral(format!("{} is no longer timed out.", target.display_name));
    Ok(())
}
