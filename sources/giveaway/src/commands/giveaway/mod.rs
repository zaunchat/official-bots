//! `/giveaway`: runs giveaways. `start` posts one, `end` ends one early, `reroll` draws new
//! winners of an ended one, `cancel` calls one off, `list` shows them. Offered to members who
//! can manage the community (`default_member_permissions`); the owner can give it to another
//! role in the bot's command permissions. Entering is the card's button, for everyone who can
//! see it. The answers are shown only to whoever asked; the card and the winners are public.

mod cancel;
mod end;
mod list;
mod reroll;
mod start;

use zaun_bot::prelude::*;
use zaun_bot::types::OptionKind;

use crate::model::{MAX_PRIZE_CHARS, MAX_WINNERS};
use crate::{Giveaways, now, render, store};

pub const NAME: &str = "giveaway";
/// `MANAGE_COMMUNITY`: who runs giveaways.
const MANAGE_COMMUNITY: u64 = 1 << 3;

/// The `id` option: a giveaway's number, with suggestions.
fn id_option(what: &str) -> CommandOptionBuilder {
    CommandOptionBuilder::integer("id", what)
        .required()
        .range(1.0, f64::from(u32::MAX))
        .autocomplete()
}

pub fn definition() -> ApplicationCommand {
    let prize_max = u16::try_from(MAX_PRIZE_CHARS).unwrap_or(200);
    SlashCommand::new(NAME, "Run giveaways")
        .default_member_permissions(MANAGE_COMMUNITY)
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
                .option(CommandOptionBuilder::new(
                    OptionKind::Channel,
                    "channel",
                    "Where to post it (this channel if empty)",
                ))
                .option(CommandOptionBuilder::new(
                    OptionKind::Role,
                    "role",
                    "Only members with this role may enter",
                ))
                .option(CommandOptionBuilder::new(
                    OptionKind::Boolean,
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
        .build()
}

pub fn run(bot: &mut Giveaways, ctx: &Context, command: &CommandData) {
    match command.sub_command.as_deref().unwrap_or_default() {
        "start" => start::run(bot, ctx, command),
        "end" => end::run(bot, ctx, command),
        "reroll" => reroll::run(ctx, command),
        "cancel" => cancel::run(bot, ctx, command),
        "list" => list::run(ctx),
        _ => {}
    }
}

/// The `id` the member gave, as a giveaway number.
fn number(command: &CommandData) -> Option<u32> {
    command.int("id").and_then(|n| u32::try_from(n).ok())
}

/// Suggestions for `id`: the running giveaways (for `reroll`, the ended ones), newest first.
pub fn autocomplete(command: &CommandData) -> Vec<Choice> {
    let ended = command.sub_command.as_deref() == Some("reroll");
    let t = now();
    store::all()
        .iter()
        .rev()
        .filter(|g| g.is_running() != ended)
        .take(25)
        .map(|g| Choice {
            name: clip(&render::line(g, t), 100),
            name_localizations: Vec::new(),
            value: ChoiceValue::Integer(i64::from(g.number)),
        })
        .collect()
}

/// Shortens text for a suggestion.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        format!("{}…", text.chars().take(max - 1).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_fit() {
        assert_eq!(clip("short", 100), "short");
        let long = clip(&"x".repeat(150), 100);
        assert_eq!(long.chars().count(), 100);
        assert!(long.ends_with('…'));
    }
}
