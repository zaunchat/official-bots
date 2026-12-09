//! `/ticket`: work on a ticket.
//!
//! - Members close and list their own tickets: the newest one they are in, or the `number`
//!   they pick.
//! - In the staff channel, the staff close, claim, add or remove members, answer (`reply`)
//!   and list every open ticket, by `number`. `claim`, `add`, `remove` and `reply` work only
//!   there.
//!
//! `number` suggests the open tickets the caller may work on as they type.

use zaun_bot::messages;
use zaun_bot::prelude::*;
use zaun_bot::types::{OptionKind, OptionValue};

use crate::model::{Ticket, tag};
use crate::text::{self, cut};
use crate::{Tickets, relay, store, tickets};

pub const NAME: &str = "ticket";

pub fn definition() -> ApplicationCommand {
    let number = |required: bool| {
        let o = CommandOptionBuilder::integer("number", "The ticket's number")
            .range(1.0, 1e9)
            .autocomplete();
        if required { o.required() } else { o }
    };
    SlashCommand::new(NAME, "Work on a ticket")
        .sub_command(
            SubCommand::new(
                "close",
                "Close a ticket (yours, or any in the staff channel)",
            )
            .option(number(false))
            .option(CommandOptionBuilder::string("reason", "Why").length(1, 500)),
        )
        .sub_command(SubCommand::new("claim", "Staff: take a ticket on").option(number(true)))
        .sub_command(
            SubCommand::new("add", "Staff: add a member to a ticket")
                .option(number(true))
                .option(CommandOptionBuilder::new(OptionKind::User, "member", "Who").required()),
        )
        .sub_command(
            SubCommand::new("remove", "Staff: take a member out of a ticket")
                .option(number(true))
                .option(CommandOptionBuilder::new(OptionKind::User, "member", "Who").required()),
        )
        .sub_command(
            SubCommand::new("reply", "Staff: answer a ticket (or reply to its messages)")
                .option(number(true))
                .option(
                    CommandOptionBuilder::string("text", "The answer")
                        .required()
                        .length(1, 3800),
                ),
        )
        .sub_command(SubCommand::new(
            "list",
            "Open tickets (yours, or all in the staff channel)",
        ))
        .build()
}

pub fn run(bot: &mut Tickets, ctx: &Context, command: &CommandData) {
    let staff = bot.is_staff_channel(&ctx.channel_id);
    let sub = command.sub_command.as_deref().unwrap_or_default();
    if sub == "list" {
        list(bot, ctx, staff);
        return;
    }
    let staff_only = matches!(sub, "claim" | "add" | "remove" | "reply");
    if staff_only && !staff {
        let _ = ctx.reply_ephemeral(format!("Staff use this in {}.", bot.settings.staff_label()));
        return;
    }
    let Some(number) = which(bot, ctx, command, staff) else {
        let text = if staff {
            "Say which ticket: `number`."
        } else {
            "You have no open ticket with that number."
        };
        let _ = ctx.reply_ephemeral(text);
        return;
    };
    match sub {
        "close" => {
            let reason = command
                .str("reason")
                .map(str::trim)
                .filter(|r| !r.is_empty())
                .map(|r| cut(r, 500));
            tickets::close(bot, ctx, number, reason, staff);
        }
        "claim" => tickets::claim(bot, ctx, number),
        "add" | "remove" => {
            let member = match command.value("member") {
                Some(OptionValue::Id(id)) => command
                    .resolved
                    .members
                    .iter()
                    .find(|m| &m.member_id == id)
                    .cloned()
                    .or_else(|| zaun_bot::community::get_member(id).ok()),
                _ => None,
            };
            tickets::add_or_remove(bot, ctx, number, member, sub == "add");
        }
        "reply" => reply(bot, ctx, command, number),
        _ => {}
    }
}

/// The open tickets the caller may work on, newest first, as `#0007 · Name · Category`.
pub fn autocomplete(bot: &Tickets, ctx: &Context) -> Vec<Choice> {
    let staff = bot.is_staff_channel(&ctx.channel_id);
    bot.open
        .values()
        .rev()
        .filter(|t| staff || t.has_member(&ctx.member.member_id))
        .take(25)
        .map(|t| Choice {
            name: cut(
                &format!(
                    "{} · {}{}",
                    tag(t.number),
                    t.opener_name,
                    t.category
                        .as_deref()
                        .map(|c| format!(" · {c}"))
                        .unwrap_or_default()
                ),
                100,
            ),
            name_localizations: Vec::new(),
            value: ChoiceValue::Integer(i64::from(t.number)),
        })
        .collect()
}

/// `/ticket list`: every open ticket in the staff channel, else the caller's.
fn list(bot: &Tickets, ctx: &Context, staff: bool) {
    let list: Vec<String> = bot
        .open
        .values()
        .filter(|t| staff || t.has_member(&ctx.member.member_id))
        .map(text::list_line)
        .collect();
    let text = if list.is_empty() {
        "No open tickets.".to_owned()
    } else {
        cut(&list.join("\n"), 3900)
    };
    let _ = ctx.reply_ephemeral(text);
}

/// The ticket the command is about: the `number` given (staff) or the caller's.
fn which(bot: &Tickets, ctx: &Context, command: &CommandData, staff: bool) -> Option<u32> {
    let given = command.int("number").and_then(|n| u32::try_from(n).ok());
    if staff {
        return given;
    }
    let mine: Vec<&Ticket> = bot
        .open
        .values()
        .filter(|t| t.has_member(&ctx.member.member_id))
        .collect();
    match given {
        Some(n) => mine.iter().find(|t| t.number == n).map(|t| t.number),
        None => mine.last().map(|t| t.number),
    }
}

/// `/ticket reply`: the answer goes to the ticket's members, and a copy stays in the staff
/// channel so the conversation reads in one place.
fn reply(bot: &mut Tickets, ctx: &Context, command: &CommandData, number: u32) {
    let text = command.str("text").unwrap_or_default().trim().to_owned();
    if text.is_empty() {
        let _ = ctx.reply_ephemeral("Say what to answer.");
        return;
    }
    let source = format!("command:{}", ctx.id);
    let who = (
        ctx.member.member_id.as_str(),
        ctx.member.display_name.as_str(),
    );
    let answer = match relay::staff_reply(bot, number, who, &text, &source) {
        Ok(_) => {
            // Keep a copy in the staff channel, so the conversation reads in one place.
            let shown = format!(
                "**{} · Staff · {}:** {text}",
                tag(number),
                mention::member(&ctx.member.member_id)
            );
            if let Some(staff_channel) = bot.settings.staff_channel.clone()
                && let Ok(id) = messages::send(
                    &staff_channel,
                    &Reply::new().content(cut(&shown, relay::MAX + 100)).build(),
                    None,
                )
                && let Some(t) = bot.open.get_mut(&number)
            {
                t.staff_messages.push(id);
                let t = t.clone();
                store::save_ticket(&t);
            }
            format!("Sent to ticket {}.", tag(number))
        }
        Err(why) => format!("Not delivered: {why}."),
    };
    let _ = ctx.reply_ephemeral(answer);
}
