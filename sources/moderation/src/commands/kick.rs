//! `/kick`: removes a member from the community; they can join again with a new invitation.
//! They are told by direct message first (once out, a message may no longer reach them), and
//! the mod log records it.

use zaun_bot::prelude::*;

use super::{member_option, reason, reason_option, tell};
use crate::modlog::{self, ORANGE, entry, reason_line};
use crate::text::refused;
use crate::{Moderation, members};

pub const NAME: &str = "kick";

pub fn definition() -> CreateCommand {
    CreateCommand::new(
        NAME,
        "Remove a member (they can join again with an invitation)",
    )
    .needs(Permissions::KICK_MEMBERS)
    .option(member_option("Who to kick"))
    .option(reason_option("Why"))
}

pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandInteraction) -> Result {
    let target = members::target(bot, ctx, command)?;
    let reason = reason(command)?;
    let because = reason
        .as_deref()
        .map(|r| format!(": {r}"))
        .unwrap_or_default();
    // Told first: once they are out, a direct message may no longer reach them.
    let told = members::notify(
        bot,
        &target,
        format!(
            "You were removed from the community{because}. You can join again with a new \
             invitation."
        ),
    );
    if let Err(e) = target.kick(reason.as_deref()) {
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
                ("Moderator", mention::member(&command.member().member_id)),
                ("Reason", reason_line(reason.as_deref())),
            ],
        ),
    );
    let _ = tell(command, format!("Kicked {}.", target.display_name));
    Ok(())
}
