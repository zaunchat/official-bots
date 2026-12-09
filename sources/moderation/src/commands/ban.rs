//! `/ban`: bans a member, and can delete their messages of the last hour, day or 7 days. They
//! are told by direct message first (once out, a message may no longer reach them), the mod
//! log records it, and the ban is remembered for `/unban`'s suggestions.

use zaun_bot::moderation;
use zaun_bot::prelude::*;

use super::{BAN_MEMBERS, member_option, reason, reason_option};
use crate::bans::{self, BanRecord};
use crate::modlog::{self, RED, entry, reason_line};
use crate::text::refused;
use crate::{Moderation, duration, members, now, settings};

pub const NAME: &str = "ban";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Ban a member")
        .default_member_permissions(BAN_MEMBERS)
        .option(member_option("Who to ban"))
        .option(reason_option("Why"))
        .option(
            CommandOptionBuilder::string("delete_messages", "Also delete their recent messages")
                .choice("none", "none")
                .choice("the last hour", "1h")
                .choice("the last day", "1d")
                .choice("the last 7 days", "7d"),
        )
        .build()
}

pub fn run(bot: &Moderation, ctx: &Context, command: &CommandData) {
    let Some(target) = members::target(bot, ctx, command) else {
        return;
    };
    let Some(reason) = reason(ctx, command) else {
        return;
    };
    let because = reason
        .as_deref()
        .map(|r| format!(": {r}"))
        .unwrap_or_default();
    // Told first: once they are out, a direct message may no longer reach them.
    let told = members::notify(
        bot,
        &target.member_id,
        format!("You were banned from the community{because}"),
    );
    let delete = settings::ban_delete_secs(command.str("delete_messages"));
    if let Err(e) = moderation::ban(&target.member_id, reason.as_deref(), delete) {
        let mut text = refused("ban them", &e, "Ban members");
        if told {
            text.push_str(" (They already got the direct message.)");
        }
        let _ = ctx.reply_ephemeral(text);
        return;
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
        ("Moderator", mention::member(&ctx.member.member_id)),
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
        at: now(),
        by_me: true,
    });
    modlog::post(bot, entry("Banned", RED, &lines));
    let _ = ctx.reply_ephemeral(format!("Banned {}.", target.display_name));
}
