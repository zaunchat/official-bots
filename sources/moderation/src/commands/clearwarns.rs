//! `/clearwarns`: clears all of a member's warnings, or one of them by its number. Numbers are
//! never reused, so the member's next warning still gets a new one.

use zaun_bot::prelude::*;

use super::{TIMEOUT_MEMBERS, member_option};
use crate::modlog::{self, BLUE, entry};
use crate::settings::Warnings;
use crate::{Moderation, members, store};

pub const NAME: &str = "clearwarns";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Clear a member's warnings, or one of them")
        .default_member_permissions(TIMEOUT_MEMBERS)
        .option(member_option("Whose warnings"))
        .option(
            CommandOptionBuilder::integer("warning", "The number of one warning (all if empty)")
                .range(1.0, 1e9),
        )
        .build()
}

pub fn run(bot: &Moderation, ctx: &Context, command: &CommandData) {
    let Some(target) = members::picked(command, "member") else {
        let _ = ctx.reply_ephemeral("Pick a member.");
        return;
    };
    let key = store::warnings(&target.member_id);
    let mut warns: Warnings = store::load(&key).unwrap_or_default();
    let (title, answer) = match command.int("warning") {
        Some(n) => {
            let removed = u32::try_from(n).is_ok_and(|n| warns.remove(n));
            if !removed {
                let _ =
                    ctx.reply_ephemeral(format!("{} has no warning #{n}.", target.display_name));
                return;
            }
            (
                format!("Warning #{n} removed"),
                format!("Removed warning #{n} of {}.", target.display_name),
            )
        }
        None => {
            let n = warns.list.len();
            warns.list.clear();
            (
                "Warnings cleared".to_owned(),
                format!("Cleared {n} warning(s) of {}.", target.display_name),
            )
        }
    };
    let saved = if warns.list.is_empty() {
        store::delete(&key)
    } else {
        store::save(&key, &warns)
    };
    if let Err(code) = saved {
        log_info!("warnings not saved: {code}");
        let _ = ctx.reply_ephemeral("I couldn't save that (my storage is full or not granted).");
        return;
    }
    modlog::post(
        bot,
        entry(
            &title,
            BLUE,
            &[
                ("Member", mention::member(&target.member_id)),
                ("Moderator", mention::member(&ctx.member.member_id)),
                ("Warnings left", warns.list.len().to_string()),
            ],
        ),
    );
    let _ = ctx.reply_ephemeral(answer);
}
