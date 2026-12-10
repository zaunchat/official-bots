//! `/warnings`: a member's warnings, newest first (the last 20), each with its number, reason,
//! moderator and age. The answer is shown only to whoever asked.

use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;
use zaun_bot::text::truncate;
use zaun_bot::time::now_ms;

use super::member_option;
use crate::settings::Warnings;
use crate::{Moderation, duration, members, store};

pub const NAME: &str = "warnings";
/// How many warnings the answer lists.
const SHOWN: usize = 20;

pub fn definition() -> SlashCommand {
    SlashCommand::new(NAME, "A member's warnings")
        .needs(Permissions::TIMEOUT_MEMBERS)
        .option(member_option("Whose warnings"))
}

pub fn run(_: &mut Moderation, ctx: &Context, command: &CommandData) -> HandlerResult {
    let target = members::picked(command)?;
    let warns: Warnings = store::load(&store::warnings(&target.member_id)).unwrap_or_default();
    if warns.list.is_empty() {
        let _ = ctx.reply_ephemeral(format!("{} has no warnings.", target.display_name));
        return Ok(());
    }
    let at = now_ms();
    let mut text = format!(
        "**{} warning{}** for {}:\n",
        warns.list.len(),
        if warns.list.len() == 1 { "" } else { "s" },
        mention::member(&target.member_id)
    );
    let shown = warns.list.iter().rev().take(SHOWN);
    for w in shown {
        text.push_str(&format!(
            "`#{}` {} · by {}, {}\n",
            w.id,
            truncate(&w.reason, 150),
            mention::member(&w.by),
            duration::ago(w.at, at)
        ));
    }
    if warns.list.len() > SHOWN {
        text.push_str("…and older ones.\n");
    }
    let _ = ctx.reply_ephemeral(truncate(&text, 3900));
    Ok(())
}
