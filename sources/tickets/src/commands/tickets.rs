//! `/tickets`: sets tickets up. Picks the staff channel (whoever can see it reads every
//! ticket), a staff role to mention, a log channel for opens, claims, closes and transcripts,
//! how many open tickets a member may have, and the categories; posts the **Open a ticket**
//! panel; shows the settings. Offered to members who can manage the community
//! (`default_member_permissions`); the answers are shown only to whoever asked.

use zaun_bot::messages;
use zaun_bot::prelude::*;
use zaun_bot::types::{OptionKind, OptionValue};

use crate::{Tickets, model, store, text};

pub const NAME: &str = "tickets";
/// `MANAGE_COMMUNITY`: who sets tickets up.
const MANAGE_COMMUNITY: u64 = 1 << 3;

pub fn definition() -> ApplicationCommand {
    let channel =
        |what: &str| CommandOptionBuilder::new(OptionKind::Channel, "channel", what).required();
    SlashCommand::new(NAME, "Set up tickets")
        .default_member_permissions(MANAGE_COMMUNITY)
        .sub_command(
            SubCommand::new(
                "staff-channel",
                "Where the staff work on tickets (keep it private)",
            )
            .option(channel("The staff channel")),
        )
        .sub_command(
            SubCommand::new(
                "staff-role",
                "A role to mention when a ticket opens (empty: none)",
            )
            .option(CommandOptionBuilder::new(
                OptionKind::Role,
                "role",
                "The staff role",
            )),
        )
        .sub_command(
            SubCommand::new(
                "log-channel",
                "Log opens, claims and closes, with transcripts (empty: no log)",
            )
            .option(CommandOptionBuilder::new(
                OptionKind::Channel,
                "channel",
                "The log channel",
            )),
        )
        .sub_command(
            SubCommand::new("limit", "How many open tickets a member may have").option(
                CommandOptionBuilder::integer("tickets", "1 to 3")
                    .required()
                    .range(1.0, 3.0),
            ),
        )
        .sub_command(
            SubCommand::new(
                "categories",
                "Categories to pick from, like Support, Report, Appeal (empty: none)",
            )
            .option(CommandOptionBuilder::string("list", "Separated by commas").length(1, 600)),
        )
        .sub_command(
            SubCommand::new("panel", "Post the Open a ticket button in a channel")
                .option(channel("Where members open tickets"))
                .option(CommandOptionBuilder::string("title", "The panel's title").length(1, 200))
                .option(CommandOptionBuilder::string("text", "The panel's text").length(1, 2000)),
        )
        .sub_command(SubCommand::new("show", "Show the settings"))
        .build()
}

pub fn run(bot: &mut Tickets, ctx: &Context, command: &CommandData) {
    let sub = command.sub_command.as_deref().unwrap_or_default();
    let mut next = bot.settings.clone();
    let channel_named = |name: &str| -> Option<(String, Option<String>)> {
        let Some(OptionValue::Id(id)) = command.value(name) else {
            return None;
        };
        let label = command
            .resolved
            .channels
            .iter()
            .find(|c| &c.channel_id == id)
            .map(|c| c.name.clone());
        Some((id.clone(), label))
    };
    let answer = match sub {
        "staff-channel" => {
            let Some((id, name)) = channel_named("channel") else {
                let _ = ctx.reply_ephemeral("Pick a channel.");
                return;
            };
            next.staff_channel = Some(id);
            next.staff_channel_name = name;
            format!(
                "Tickets are worked on in {}. **Make sure only your staff can see it**: \
                 everyone who can see it reads every ticket.",
                next.staff_label()
            )
        }
        "staff-role" => match command.value("role") {
            Some(OptionValue::Id(id)) => {
                next.staff_role = Some(id.clone());
                format!(
                    "New tickets mention {}. (It notifies only if the role can be mentioned.)",
                    mention::role(id)
                )
            }
            _ => {
                next.staff_role = None;
                "New tickets mention nobody.".to_owned()
            }
        },
        "log-channel" => match channel_named("channel") {
            Some((id, name)) => {
                next.log_channel = Some(id);
                next.log_channel_name = name;
                format!(
                    "Opens, claims and closes are logged in {}, with each ticket's transcript \
                     when it closes.",
                    next.log_label()
                )
            }
            None => {
                next.log_channel = None;
                next.log_channel_name = None;
                "No log: closed tickets' transcripts are not kept.".to_owned()
            }
        },
        "limit" => {
            let n = command.int("tickets").unwrap_or(1);
            let n = u8::try_from(n).unwrap_or(1).clamp(1, model::LIMIT_MAX);
            next.limit = n;
            format!(
                "A member may have {n} open ticket{} at a time.",
                if n == 1 { "" } else { "s" }
            )
        }
        "categories" => match model::parse_categories(command.str("list").unwrap_or_default()) {
            Ok(list) if list.is_empty() => {
                next.categories = list;
                "Members won't pick a category.".to_owned()
            }
            Ok(list) => {
                let shown = list.join(", ");
                next.categories = list;
                format!("Members pick one of: {shown}.")
            }
            Err(why) => {
                let _ = ctx.reply_ephemeral(format!("I can't use that list: {why}."));
                return;
            }
        },
        "panel" => {
            let Some((id, _)) = channel_named("channel") else {
                let _ = ctx.reply_ephemeral("Pick a channel.");
                return;
            };
            post_panel(ctx, command, &next, &id);
            return;
        }
        "show" => {
            let _ = ctx.reply_ephemeral(text::settings(&bot.settings, bot.open.len()));
            return;
        }
        _ => return,
    };
    match store::save(store::SETTINGS, &next) {
        Ok(()) => {
            bot.settings = next;
            let _ = ctx.reply_ephemeral(answer);
        }
        Err(code) => {
            log_info!("settings not saved: {code}");
            let _ =
                ctx.reply_ephemeral("I couldn't save that (my storage is full or not granted).");
        }
    }
}

/// `/tickets panel`: posts the **Open a ticket** button in `channel`, once there is a staff
/// channel for the tickets to go to.
fn post_panel(ctx: &Context, command: &CommandData, settings: &model::Settings, channel: &str) {
    if settings.staff_channel.is_none() {
        let _ = ctx.reply_ephemeral("Pick the staff channel first: `/tickets staff-channel`.");
        return;
    }
    let title = command.str("title").unwrap_or("Need help?");
    let body = command.str("text").unwrap_or(
        "Press the button to open a ticket. You talk with the staff in a direct message with \
         me, and only the staff read it.",
    );
    let _ = match messages::send(channel, &text::panel(title, body).build(), None) {
        Ok(_) => ctx.reply_ephemeral("The panel is posted."),
        Err(e) => ctx.reply_ephemeral(format!(
            "I couldn't post there ({}): check that I can see it, send messages and embed links.",
            e.code
        )),
    };
}
