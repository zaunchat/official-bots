//! `/ticket`: open a ticket, or work on the one whose channel you are in.
//!
//! - `open [type] [reason]`: anyone, anywhere (the panel's buttons do the same).
//! - In a ticket's channel: `close [reason]` (its members and the staff); `claim`, `add`,
//!   `remove`, `rename`, `reopen`, `transcript` and `delete` (the staff).

use zaun_bot::prelude::*;
use zaun_bot::types::OptionKind;

use crate::{Tickets, tickets};

pub const NAME: &str = "ticket";

pub fn definition() -> ApplicationCommand {
    let member =
        |what: &str| CommandOptionBuilder::new(OptionKind::User, "member", what).required();
    SlashCommand::new(NAME, "Open a ticket, or work on this one")
        .sub_command(
            SubCommand::new("open", "Open a ticket")
                .option(CommandOptionBuilder::string("type", "What kind").autocomplete())
                .option(
                    CommandOptionBuilder::string("reason", "What you need help with")
                        .length(5, 1000),
                ),
        )
        .sub_command(
            SubCommand::new("close", "Close this ticket")
                .option(CommandOptionBuilder::string("reason", "Why").length(1, 500)),
        )
        .sub_command(SubCommand::new("claim", "Staff: take this ticket on"))
        .sub_command(
            SubCommand::new("add", "Staff: let a member into this ticket").option(member("Who")),
        )
        .sub_command(
            SubCommand::new("remove", "Staff: take a member out of this ticket")
                .option(member("Who")),
        )
        .sub_command(
            SubCommand::new("rename", "Staff: rename this ticket's channel").option(
                CommandOptionBuilder::string("name", "The new name")
                    .required()
                    .length(1, 100),
            ),
        )
        .sub_command(SubCommand::new(
            "reopen",
            "Staff: open this closed ticket again",
        ))
        .sub_command(SubCommand::new(
            "transcript",
            "Staff: save this ticket's transcript now",
        ))
        .sub_command(SubCommand::new(
            "delete",
            "Staff: delete this closed ticket's channel",
        ))
        .build()
}

pub fn run(bot: &mut Tickets, ctx: &Context, command: &CommandData) {
    let sub = command.sub_command.as_deref().unwrap_or_default();
    if sub == "open" {
        open(bot, ctx, command);
        return;
    }
    let Some(n) = tickets::here(bot, ctx) else {
        let _ = ctx.reply_ephemeral("Use this in a ticket's channel.");
        return;
    };
    let member = || command.resolved.members.first().cloned();
    match sub {
        "close" => {
            let reason = command.str("reason").map(str::to_owned);
            tickets::close(bot, ctx, n, reason);
        }
        "claim" => tickets::claim(bot, ctx, n),
        "add" | "remove" => match member() {
            Some(m) => tickets::add_or_remove(bot, ctx, n, &m, sub == "add"),
            None => {
                let _ = ctx.reply_ephemeral("Pick a member.");
            }
        },
        "rename" => tickets::rename(bot, ctx, n, command.str("name").unwrap_or_default()),
        "reopen" => tickets::reopen(bot, ctx, n),
        "transcript" => tickets::file_transcript(bot, ctx, n),
        "delete" => tickets::delete(bot, ctx, n),
        _ => {}
    }
}

/// `/ticket open`: the type picked (else the first), the reason given (else the form).
fn open(bot: &mut Tickets, ctx: &Context, command: &CommandData) {
    let picked = command.str("type").unwrap_or_default();
    let kind = bot
        .settings
        .types
        .iter()
        .find(|t| t.key == picked || t.name.eq_ignore_ascii_case(picked))
        .or_else(|| bot.settings.types.first())
        .map(|t| t.key.clone());
    let Some(kind) = kind else {
        let _ = ctx.reply_ephemeral("Tickets aren't set up yet: ask the staff.");
        return;
    };
    match command
        .str("reason")
        .map(str::trim)
        .filter(|r| !r.is_empty())
    {
        Some(reason) => {
            let _ = ctx.defer(true);
            tickets::open(bot, ctx, &kind, reason.to_owned());
        }
        None => crate::components::open::show_form(bot, ctx, &kind),
    }
}

/// Suggestions for `open`'s `type`.
pub fn autocomplete(bot: &Tickets) -> Vec<Choice> {
    bot.settings
        .types
        .iter()
        .map(|t| text_choice(t.name.clone(), t.key.clone()))
        .collect()
}
