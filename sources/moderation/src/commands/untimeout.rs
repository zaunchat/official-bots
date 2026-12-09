//! `/untimeout`: lifts a member's timeout early. The mod log records it.

use zaun_bot::community;
use zaun_bot::prelude::*;

use super::{TIMEOUT_MEMBERS, member_option, reason, reason_option};
use crate::modlog::{self, GREEN, entry, reason_line};
use crate::text::refused;
use crate::{Moderation, members, now};

pub const NAME: &str = "untimeout";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Lift a member's timeout")
        .default_member_permissions(TIMEOUT_MEMBERS)
        .option(member_option("Whose timeout"))
        .option(reason_option("Why"))
        .build()
}

pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandData) {
    let Some(target) = members::target(bot, ctx, command) else {
        return;
    };
    let Some(reason) = reason(ctx, command) else {
        return;
    };
    if let Err(e) = community::timeout(&target.member_id, None, reason.as_deref()) {
        let _ = ctx.reply_ephemeral(refused("lift their timeout", &e, "Timeout members"));
        return;
    }
    bot.timed_out.insert(target.member_id.clone(), now());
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
}
