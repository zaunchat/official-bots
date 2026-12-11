//! `/reminders`: lists the reminders you set, soonest first, with a menu to cancel one (the
//! menu is handled in `components/cancel.rs`). For everyone; the list is shown only to whoever
//! asked.

use zaun_bot::prelude::*;
use zaun_bot::text::truncate;

use crate::components::cancel;
use crate::{Reminders, now, store, when};

pub const NAME: &str = "reminders";
/// The most reminders the cancel menu offers (the host's limit for a select menu).
const MENU_OPTIONS: usize = 25;

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "See your reminders and cancel one")
}

pub fn run(_: &mut Reminders, _: &Context, cmd: &CommandInteraction) -> Result {
    let _ = cmd.reply(list(&cmd.member().member_id));
    Ok(())
}

/// The list of `member`'s reminders and the cancel menu, shown only to them. Also shown again
/// after they cancel one.
pub fn list(member: &str) -> CreateReply {
    let list = store::mine(member);
    if list.is_empty() {
        return CreateReply::new()
            .content("You have no reminders waiting. Set one with /remind.")
            .ephemeral(true);
    }
    let t = now();
    let lines: Vec<String> = list
        .iter()
        .map(|(_, r)| {
            format!(
                "• {}: {}",
                when::say(r.due.saturating_sub(t)),
                truncate(&r.text, 80)
            )
        })
        .collect();
    let options: Vec<(String, String)> = list
        .iter()
        .take(MENU_OPTIONS)
        .map(|(k, r)| {
            (
                truncate(
                    &format!("{}: {}", when::say(r.due.saturating_sub(t)), r.text),
                    100,
                ),
                k.clone(),
            )
        })
        .collect();
    let refs: Vec<(&str, &str)> = options
        .iter()
        .map(|(l, v)| (l.as_str(), v.as_str()))
        .collect();
    CreateReply::new()
        .content(format!("Your reminders:\n{}", lines.join("\n")))
        .row(CreateActionRow::select(
            CreateSelectMenu::strings(cancel::ID, &refs).placeholder("Cancel a reminder…"),
        ))
        .ephemeral(true)
}
