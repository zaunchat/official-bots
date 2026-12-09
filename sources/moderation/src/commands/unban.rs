//! `/unban`: lifts a ban. While the moderator types, the bot suggests the bans it remembers
//! (by name and reason). It can't lift bans it made itself: the host never lets a bot do
//! that, so it says who can.

use zaun_bot::moderation;
use zaun_bot::prelude::*;
use zaun_bot::types::OptionValue;

use super::{BAN_MEMBERS, reason, reason_option};
use crate::bans;
use crate::modlog::{self, GREEN, entry, reason_line};
use crate::text::{cut, refused};
use crate::{Moderation, settings};

pub const NAME: &str = "unban";
/// The most suggestions the host shows.
const SUGGESTIONS: usize = 25;

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Lift a ban")
        .default_member_permissions(BAN_MEMBERS)
        .option(
            CommandOptionBuilder::string("member", "The banned member (pick, or paste their id)")
                .required()
                .autocomplete(),
        )
        .option(reason_option("Why"))
        .build()
}

pub fn run(bot: &Moderation, ctx: &Context, command: &CommandData) {
    let Some(member) = command.str("member").and_then(settings::member_id) else {
        let _ =
            ctx.reply_ephemeral("Pick a banned member from the list, or paste their member id.");
        return;
    };
    if bans::list().iter().any(|b| b.member == member && b.by_me) {
        let _ = ctx.reply_ephemeral(
            "I banned them, and the host never lets a bot lift its own bans. The owner, or a \
             moderator ranked above me, can lift it in the app.",
        );
        return;
    }
    let Some(reason) = reason(ctx, command) else {
        return;
    };
    if let Err(e) = moderation::unban(&member, reason.as_deref()) {
        let text = if e.code == "FORBIDDEN" {
            "I couldn't lift that ban: the host refused. I can only lift bans made by members \
             ranked below me (not my own), and I need the Ban members permission."
                .to_owned()
        } else {
            refused("lift that ban", &e, "Ban members")
        };
        let _ = ctx.reply_ephemeral(text);
        return;
    }
    bans::forget(&member);
    modlog::post(
        bot,
        entry(
            "Unbanned",
            GREEN,
            &[
                ("Member", mention::member(&member)),
                ("Moderator", mention::member(&ctx.member.member_id)),
                ("Reason", reason_line(reason.as_deref())),
            ],
        ),
    );
    let _ = ctx.reply_ephemeral(format!(
        "Lifted the ban of {}. They can join again with an invitation.",
        mention::member(&member)
    ));
}

/// The remembered bans that match what the moderator typed, newest first.
pub fn autocomplete(command: &CommandData) -> Vec<Choice> {
    let typed = match command.focused() {
        Some((_, OptionValue::Text(t))) => t.to_lowercase(),
        _ => String::new(),
    };
    bans::list()
        .iter()
        .rev()
        .filter_map(|b| {
            let name = b
                .name
                .clone()
                .unwrap_or_else(|| format!("member {}", cut(&b.member, 9)));
            let label = match &b.reason {
                Some(r) => format!("{name} · {r}"),
                None => name,
            };
            let hay = format!("{} {}", label.to_lowercase(), b.member.to_lowercase());
            hay.contains(&typed)
                .then(|| text_choice(cut(&label, 100), b.member.clone()))
        })
        .take(SUGGESTIONS)
        .collect()
}
