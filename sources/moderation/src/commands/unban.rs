//! `/unban`: lifts a ban. While the moderator types, the bot suggests the bans it remembers
//! (by name and reason). It can't lift bans it made itself: the host never lets a bot do
//! that, so it says who can.

use zaun_bot::prelude::*;
use zaun_bot::text::truncate;
use zaun_bot::types::OptionValue;

use super::{reason, reason_option, tell};
use crate::bans;
use crate::modlog::{self, GREEN, entry, reason_line};
use crate::text::refused;
use crate::{Moderation, settings};

pub const NAME: &str = "unban";
/// The most suggestions the host shows.
const SUGGESTIONS: usize = 25;

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Lift a ban")
        .needs(Permissions::BAN_MEMBERS)
        .option(
            CreateCommandOption::string("member", "The banned member (pick, or paste their id)")
                .required()
                .autocomplete(),
        )
        .option(reason_option("Why"))
}

pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandInteraction) -> Result {
    let member = command
        .option("member")
        .string()
        .ok()
        .and_then(settings::member_id)
        .ok_or("Pick a banned member from the list, or paste their member id.")?;
    if bans::list().iter().any(|b| b.member == member && b.by_me) {
        return Err(
            "I banned them, and the host never lets a bot lift its own bans. The owner, or a \
                    moderator ranked above me, can lift it in the app."
                .into(),
        );
    }
    let reason = reason(command)?;
    if let Err(e) = ctx.community().bans().remove(&member, reason.as_deref()) {
        let text = if e.code == "FORBIDDEN" {
            "I couldn't lift that ban: the host refused. I can only lift bans made by members \
             ranked below me (not my own), and I need the Ban members permission."
                .to_owned()
        } else {
            refused("lift that ban", &e, "Ban members")
        };
        return Err(text.into());
    }
    bans::forget(&member);
    modlog::post(
        bot,
        entry(
            "Unbanned",
            GREEN,
            &[
                ("Member", mention::member(&member)),
                ("Moderator", mention::member(&command.member().member_id)),
                ("Reason", reason_line(reason.as_deref())),
            ],
        ),
    );
    let _ = tell(
        command,
        format!(
            "Lifted the ban of {}. They can join again with an invitation.",
            mention::member(&member)
        ),
    );
    Ok(())
}

/// The remembered bans that match what the moderator typed, newest first.
pub fn autocomplete(command: &AutocompleteInteraction) -> Vec<Choice> {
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
                .unwrap_or_else(|| format!("member {}", truncate(&b.member, 9)));
            let label = match &b.reason {
                Some(r) => format!("{name} · {r}"),
                None => name,
            };
            let hay = format!("{} {}", label.to_lowercase(), b.member.to_lowercase());
            hay.contains(&typed)
                .then(|| text_choice(truncate(&label, 100), b.member.clone()))
        })
        .take(SUGGESTIONS)
        .collect()
}
