//! `/purge`: deletes the most recent messages in this channel (up to 100), or only those of
//! one member. It reads up to 500 messages back to find them, and skips the owner's, which
//! the host never lets anyone delete. The mod log records how many went.
//!
//! It does not use the SDK's `moderation::purge` (`InteractionContext::purge`), which deletes
//! page by page and reads as far back as it takes: `/purge` reads at most 500 messages,
//! deletes once, and tells a refused read from a refused delete.

use zaun_bot::moderation;
use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;

use crate::Moderation;
use crate::modlog::{self, VIOLET, entry};
use crate::text::refused;

pub const NAME: &str = "purge";
/// How much history `/purge` reads: five pages of 100.
const PURGE_PAGES: usize = 5;

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Delete the most recent messages here (up to 100)")
        .needs(Permissions::MANAGE_MESSAGES)
        .option(
            CreateCommandOption::integer("count", "How many, 1 to 100")
                .required()
                .range(1.0, 100.0),
        )
        .option(CreateCommandOption::user(
            "member",
            "Only this member's messages",
        ))
}

pub fn run(bot: &mut Moderation, _: &Context, command: &CommandInteraction) -> Result {
    let n = usize::try_from(command.option("count").integer().unwrap_or(0))
        .ok()
        .filter(|n| (1..=moderation::BULK_MAX).contains(n))
        .ok_or("Pick how many: 1 to 100.")?;
    let from = command.option("member").id().ok().map(str::to_owned);
    let _ = command.defer_ephemeral();
    let owner = bot.settings.owner.clone();
    let channel = command.channel_id().to_owned();
    let messages = command.channel().messages();
    let mut ids = Vec::new();
    let mut before = None;
    for _ in 0..PURGE_PAGES {
        let mut page = match messages.history(before, 100) {
            Ok(p) => p,
            Err(e) => {
                let _ =
                    command.edit_reply(refused("read this channel", &e, "Read message history"));
                return Ok(());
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
        let _ = command.edit_reply("There was nothing to delete.");
        return Ok(());
    }
    // So the host's bulk-delete event about these is not logged too.
    bot.purged.insert(channel.clone(), now_ms());
    match messages.bulk_delete(&ids) {
        Ok(gone) => {
            let mut lines = vec![
                ("Channel", mention::channel(&channel)),
                ("Moderator", mention::member(&command.member().member_id)),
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
            let _ = command.edit_reply(format!("Deleted {} message(s).", gone.len()));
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
            let _ = command.edit_reply(text);
        }
    }
    // Answered by editing the deferred reply, so nothing is left for the router to say.
    Ok(())
}
