//! `/kick`: removes a member from the community; they can join again with a new invitation.
//! They are told by direct message first (once out, a message may no longer reach them), and
//! the mod log records it.

use zaun_bot::community;
use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use super::{member_option, reason, reason_option};
use crate::modlog::{self, ORANGE, entry, reason_line};
use crate::text::refused;
use crate::{Moderation, members};

pub const NAME: &str = "kick";

pub fn definition() -> SlashCommand {
    SlashCommand::new(
        NAME,
        "Remove a member (they can join again with an invitation)",
    )
    .needs(Permissions::KICK_MEMBERS)
    .option(member_option("Who to kick"))
    .option(reason_option("Why"))
}

pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandData) -> HandlerResult {
    let target = members::target(bot, ctx, command)?;
    let reason = reason(command)?;
    let because = reason
        .as_deref()
        .map(|r| format!(": {r}"))
        .unwrap_or_default();
    // Told first: once they are out, a direct message may no longer reach them.
    let told = members::notify(
        bot,
        &target.member_id,
        format!(
            "You were removed from the community{because}. You can join again with a new \
             invitation."
        ),
    );
    if let Err(e) = community::kick(&target.member_id, reason.as_deref()) {
        let mut text = refused("kick them", &e, "Kick members");
        if told {
            text.push_str(" (They already got the direct message.)");
        }
        return Err(text.into());
    }
    modlog::post(
        bot,
        entry(
            "Kicked",
            ORANGE,
            &[
                (
                    "Member",
                    format!(
                        "{} ({})",
                        mention::member(&target.member_id),
                        target.display_name
                    ),
                ),
                ("Moderator", mention::member(&ctx.member.member_id)),
                ("Reason", reason_line(reason.as_deref())),
            ],
        ),
    );
    let _ = ctx.reply_ephemeral(format!("Kicked {}.", target.display_name));
    Ok(())
}
