//! `/ticket`: open a ticket, or work on the one whose channel you are in.
//!
//! - `open [type] [reason]`: anyone, anywhere (the panel's buttons do the same).
//! - In a ticket's channel: `close [reason]` (its members and the staff); `claim`, `add`,
//!   `remove`, `rename`, `reopen`, `transcript` and `delete` (the staff).

use zaun_bot::prelude::*;

use crate::{Tickets, tickets};

pub const NAME: &str = "ticket";

pub fn definition() -> CreateCommand {
    let member = |what: &str| CreateCommandOption::user("member", what).required();
    CreateCommand::new(NAME, "Open a ticket, or work on this one")
        .sub_command(
            CreateSubCommand::new("open", "Open a ticket")
                .option(CreateCommandOption::string("type", "What kind").autocomplete())
                .option(
                    CreateCommandOption::string("reason", "What you need help with")
                        .length(5, 1000),
                ),
        )
        .sub_command(
            CreateSubCommand::new("close", "Close this ticket")
                .option(CreateCommandOption::string("reason", "Why").length(1, 500)),
        )
        .sub_command(CreateSubCommand::new("claim", "Staff: take this ticket on"))
        .sub_command(
            CreateSubCommand::new("add", "Staff: let a member into this ticket")
                .option(member("Who")),
        )
        .sub_command(
            CreateSubCommand::new("remove", "Staff: take a member out of this ticket")
                .option(member("Who")),
        )
        .sub_command(
            CreateSubCommand::new("rename", "Staff: rename this ticket's channel").option(
                CreateCommandOption::string("name", "The new name")
                    .required()
                    .length(1, 100),
            ),
        )
        .sub_command(CreateSubCommand::new(
            "reopen",
            "Staff: open this closed ticket again",
        ))
        .sub_command(CreateSubCommand::new(
            "transcript",
            "Staff: save this ticket's transcript now",
        ))
        .sub_command(CreateSubCommand::new(
            "delete",
            "Staff: delete this closed ticket's channel",
        ))
}

pub fn run(bot: &mut Tickets, _: &Context, command: &CommandInteraction) -> Result {
    let ctx = command.context();
    let n = tickets::here(bot, ctx).ok_or("Use this in a ticket's channel.")?;
    let text = |name| command.option(name).string().ok();
    match command.sub_command().unwrap_or_default() {
        "close" => tickets::close(bot, ctx, n, text("reason").map(str::to_owned)),
        "claim" => tickets::claim(bot, ctx, n),
        sub @ ("add" | "remove") => {
            // From the interaction's resolved members only, as before: no host lookup.
            let member = command.data().member("member").ok_or("Pick a member.")?;
            tickets::add_or_remove(bot, ctx, n, member, sub == "add")
        }
        "rename" => tickets::rename(bot, ctx, n, text("name").unwrap_or_default()),
        "reopen" => tickets::reopen(bot, ctx, n),
        "transcript" => tickets::file_transcript(bot, ctx, n),
        "delete" => tickets::delete(bot, ctx, n),
        _ => Ok(()),
    }
}

/// `/ticket open`: the type picked (else the first), the reason given (else the form).
pub fn open(bot: &mut Tickets, _: &Context, command: &CommandInteraction) -> Result {
    let ctx = command.context();
    let picked = command.option("type").string().unwrap_or_default();
    let kind = bot
        .settings
        .types
        .iter()
        .find(|t| t.key == picked || t.name.eq_ignore_ascii_case(picked))
        .or_else(|| bot.settings.types.first())
        .map(|t| t.key.clone())
        .ok_or("Tickets aren't set up yet: ask the staff.")?;
    match command
        .option("reason")
        .string()
        .ok()
        .map(str::trim)
        .filter(|r| !r.is_empty())
    {
        Some(reason) => {
            let _ = command.defer_ephemeral();
            tickets::open(bot, ctx, &kind, reason.to_owned());
            Ok(())
        }
        None => crate::components::open::show_form(bot, ctx, &kind),
    }
}

/// Suggestions for `open`'s `type`.
pub fn autocomplete(bot: &mut Tickets, _: &Context, _: &AutocompleteInteraction) -> Vec<Choice> {
    bot.settings
        .types
        .iter()
        .map(|t| text_choice(t.name.clone(), t.key.clone()))
        .collect()
}
