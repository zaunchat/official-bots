//! `/giveaway`: runs giveaways. `start` posts one, `end` ends one early, `reroll` draws new
//! winners of an ended one, `cancel` calls one off, `list` shows them. Offered to members who
//! can manage the community (`default_member_permissions`); the owner can give it to another
//! role in the bot's command permissions. Entering is the card's button, for everyone who can
//! see it. The answers are shown only to whoever asked; the card and the winners are public.

pub mod cancel;
pub mod end;
pub mod list;
pub mod reroll;
pub mod start;

use zaun_bot::prelude::*;
use zaun_bot::text::truncate;

use crate::model::{MAX_PRIZE_CHARS, MAX_WINNERS};
use crate::{Giveaways, now, render, store};

pub const NAME: &str = "giveaway";

/// The `id` option: a giveaway's number, with suggestions.
fn id_option(what: &str) -> CommandOptionBuilder {
    CommandOptionBuilder::integer("id", what)
        .required()
        .range(1.0, f64::from(u32::MAX))
        .autocomplete()
}

pub fn definition() -> SlashCommand {
    let prize_max = u16::try_from(MAX_PRIZE_CHARS).unwrap_or(200);
    SlashCommand::new(NAME, "Run giveaways")
        .needs(Permissions::MANAGE_COMMUNITY)
        .sub_command(
            SubCommand::new("start", "Start a giveaway with an Enter button")
                .option(
                    CommandOptionBuilder::string("prize", "What you're giving away")
                        .required()
                        .length(1, prize_max),
                )
                .option(
                    CommandOptionBuilder::string(
                        "duration",
                        "How long it runs, like 30m, 1h, 2d or 1d 12h (10 seconds to 30 days)",
                    )
                    .required()
                    .length(1, 40),
                )
                .option(
                    CommandOptionBuilder::integer("winners", "How many win (1 to 20)")
                        .required()
                        .range(1.0, f64::from(MAX_WINNERS)),
                )
                .option(CommandOptionBuilder::channel(
                    "channel",
                    "Where to post it (this channel if empty)",
                ))
                .option(CommandOptionBuilder::role(
                    "role",
                    "Only members with this role may enter",
                ))
                .option(CommandOptionBuilder::boolean(
                    "host-can-win",
                    "Whether you may enter it yourself (yes if empty)",
                )),
        )
        .sub_command(
            SubCommand::new("end", "End a giveaway now and draw its winners")
                .option(id_option("The giveaway's number")),
        )
        .sub_command(
            SubCommand::new("reroll", "Draw new winners of an ended giveaway")
                .option(id_option("The giveaway's number"))
                .option(
                    CommandOptionBuilder::integer("count", "How many new winners (1 if empty)")
                        .range(1.0, f64::from(MAX_WINNERS)),
                ),
        )
        .sub_command(
            SubCommand::new("cancel", "Call off a running giveaway; nobody wins")
                .option(id_option("The giveaway's number")),
        )
        .sub_command(SubCommand::new(
            "list",
            "The giveaways running and recently ended",
        ))
}

/// The `id` the member gave, as a giveaway number.
fn number(command: &CommandData) -> Option<u32> {
    command.get("id")
}

/// Suggestions for `id`: the running giveaways (for `reroll`, the ended ones), newest first.
pub fn autocomplete(_: &mut Giveaways, _: &Context, command: &CommandData) -> Vec<Choice> {
    let ended = command.sub_command.as_deref() == Some("reroll");
    let t = now();
    store::all()
        .iter()
        .rev()
        .filter(|g| g.is_running() != ended)
        .take(25)
        .map(|g| Choice {
            name: truncate(&render::line(g, t), 100),
            name_localizations: Vec::new(),
            value: ChoiceValue::Integer(i64::from(g.number)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_fit() {
        assert_eq!(truncate("short", 100), "short");
        let long = truncate(&"x".repeat(150), 100);
        assert_eq!(long.chars().count(), 100);
        assert!(long.ends_with('…'));
    }
}
