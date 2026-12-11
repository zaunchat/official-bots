//! `/ban`: bans a member, and can delete their messages of the last hour, day or 7 days. They
//! are told by direct message first (once out, a message may no longer reach them), the mod
//! log records it, and the ban is remembered for `/unban`'s suggestions.

use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;

use super::{member_option, reason, reason_option, tell};
use crate::bans::{self, BanRecord};
use crate::modlog::{self, RED, entry, reason_line};
use crate::text::refused;
use crate::{Moderation, duration, members, settings};

pub const NAME: &str = "ban";

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Ban a member")
        .needs(Permissions::BAN_MEMBERS)
        .option(member_option("Who to ban"))
        .option(reason_option("Why"))
        .option(
            CreateCommandOption::string("delete_messages", "Also delete their recent messages")
                .choice("none", "none")
                .choice("the last hour", "1h")
                .choice("the last day", "1d")
                .choice("the last 7 days", "7d"),
        )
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
        format!("You were banned from the community{because}"),
    );
    let delete = settings::ban_delete_secs(command.option("delete_messages").string().ok());
    if let Err(e) = target.ban(reason.as_deref(), delete) {
        let mut text = refused("ban them", &e, "Ban members");
        if told {
            text.push_str(" (They already got the direct message.)");
        }
        return Err(text.into());
    }
    let mut lines = vec![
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
    ];
    if let Some(s) = delete {
        lines.push((
            "Messages deleted",
            format!("the last {}", duration::say(u64::from(s))),
        ));
    }
    bans::remember(BanRecord {
        member: target.member_id.clone(),
        name: Some(target.display_name.clone()),
        reason: reason.clone(),
        at: now_ms(),
        by_me: true,
    });
    modlog::post(bot, entry("Banned", RED, &lines));
    let _ = tell(command, format!("Banned {}.", target.display_name));
    Ok(())
}
