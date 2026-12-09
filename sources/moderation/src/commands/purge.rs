//! `/purge`: deletes the most recent messages in this channel (up to 100), or only those of
//! one member. It reads up to 500 messages back to find them, and skips the owner's, which
//! the host never lets anyone delete. The mod log records how many went.

use zaun_bot::prelude::*;
use zaun_bot::types::{OptionKind, OptionValue};
use zaun_bot::{messages, moderation};

use super::MANAGE_MESSAGES;
use crate::modlog::{self, VIOLET, entry};
use crate::text::refused;
use crate::{Moderation, now};

pub const NAME: &str = "purge";
/// How much history `/purge` reads: five pages of 100.
const PURGE_PAGES: usize = 5;

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Delete the most recent messages here (up to 100)")
        .default_member_permissions(MANAGE_MESSAGES)
        .option(
            CommandOptionBuilder::integer("count", "How many, 1 to 100")
                .required()
                .range(1.0, 100.0),
        )
        .option(CommandOptionBuilder::new(
            OptionKind::User,
            "member",
            "Only this member's messages",
        ))
        .build()
}

pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandData) {
    let n = command.int("count").unwrap_or(0);
    let Ok(n) = usize::try_from(n) else {
        let _ = ctx.reply_ephemeral("Pick how many: 1 to 100.");
        return;
    };
    if !(1..=moderation::BULK_MAX).contains(&n) {
        let _ = ctx.reply_ephemeral("Pick how many: 1 to 100.");
        return;
    }
    let from = match command.value("member") {
        Some(OptionValue::Id(id)) => Some(id.clone()),
        _ => None,
    };
    let _ = ctx.defer(true);
    let owner = bot.settings.owner.clone();
    let channel = ctx.channel_id.clone();
    let mut ids = Vec::new();
    let mut before = None;
    for _ in 0..PURGE_PAGES {
        let mut page = match messages::history(&channel, before, 100) {
            Ok(p) => p,
            Err(e) => {
                let _ = ctx.edit_original(refused("read this channel", &e, "Read message history"));
                return;
            }
        };
        let Some(oldest) = page.iter().map(|m| m.sequence).min() else {
            break;
        };
        before = Some(oldest);
        let last = page.len() < 100;
        page.sort_by_key(|m| std::cmp::Reverse(m.sequence));
        ids.extend(
            page.into_iter()
                .filter(|m| from.as_deref().is_none_or(|f| m.author_id == f))
                // The host never lets anyone delete the owner's messages.
                .filter(|m| owner.as_deref() != Some(m.author_id.as_str()))
                .map(|m| m.message_id)
                .take(n - ids.len()),
        );
        if ids.len() >= n || last {
            break;
        }
    }
    if ids.is_empty() {
        let _ = ctx.edit_original("There was nothing to delete.");
        return;
    }
    // So the host's bulk-delete event about these is not logged too.
    bot.purged.insert(channel.clone(), now());
    match moderation::bulk_delete(&channel, &ids) {
        Ok(gone) => {
            let mut lines = vec![
                ("Channel", format!("<#{channel}>")),
                ("Moderator", mention::member(&ctx.member.member_id)),
            ];
            if let Some(f) = &from {
                lines.push(("From", mention::member(f)));
            }
            modlog::post(
                bot,
                entry(
                    &format!(
                        "Purged {} message{}",
                        gone.len(),
                        if gone.len() == 1 { "" } else { "s" }
                    ),
                    VIOLET,
                    &lines,
                ),
            );
            let _ = ctx.edit_original(format!("Deleted {} message(s).", gone.len()));
        }
        Err(e) => {
            let text = if e.code == "FORBIDDEN" {
                "I couldn't delete them: the host refused. I can't delete the owner's \
                 messages (pick a `member`, or have the owner use `/mod-settings show` once \
                 so I skip theirs), and I need the Manage messages permission."
                    .to_owned()
            } else {
                refused("delete them", &e, "Manage messages")
            };
            let _ = ctx.edit_original(text);
        }
    }
}
