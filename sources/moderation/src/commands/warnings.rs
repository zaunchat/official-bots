//! `/warnings`: a member's warnings, newest first (the last 20), each with its number, reason,
//! moderator and age. The answer is shown only to whoever asked.

use zaun_bot::prelude::*;

use super::{TIMEOUT_MEMBERS, member_option};
use crate::settings::Warnings;
use crate::text::cut;
use crate::{duration, members, now, store};

pub const NAME: &str = "warnings";
/// How many warnings the answer lists.
const SHOWN: usize = 20;

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "A member's warnings")
        .default_member_permissions(TIMEOUT_MEMBERS)
        .option(member_option("Whose warnings"))
        .build()
}

pub fn run(ctx: &Context, command: &CommandData) {
    let Some(target) = members::picked(command, "member") else {
        let _ = ctx.reply_ephemeral("Pick a member.");
        return;
    };
    let warns: Warnings = store::load(&store::warnings(&target.member_id)).unwrap_or_default();
    if warns.list.is_empty() {
        let _ = ctx.reply_ephemeral(format!("{} has no warnings.", target.display_name));
        return;
    }
    let at = now();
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
            cut(&w.reason, 150),
            mention::member(&w.by),
            duration::ago(w.at, at)
        ));
    }
    if warns.list.len() > SHOWN {
        text.push_str("…and older ones.\n");
    }
    let _ = ctx.reply_ephemeral(cut(&text, 3900));
}
