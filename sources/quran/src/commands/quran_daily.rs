//! `/quran-daily`: posts an aya every day in a channel, at an hour (UTC) the moderator picks;
//! `off` stops it and `show` says where and when. Offered to members who can manage the
//! community (`default_member_permissions`); the answers are shown only to them.
//!
//! The settings are stored, and the timer for the next aya is set again after each change
//! (`events/timer.rs` posts it).

use zaun_bot::prelude::*;
use zaun_bot::types::{OptionKind, OptionValue};

use crate::QuranBot;
use crate::events;

pub const NAME: &str = "quran-daily";
/// `MANAGE_COMMUNITY`: who sets up the daily aya.
const MANAGE_COMMUNITY: u64 = 1 << 3;

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Post an aya every day in a channel")
        .default_member_permissions(MANAGE_COMMUNITY)
        .sub_command(
            SubCommand::new("channel", "Post the daily aya in this channel")
                .option(
                    CommandOptionBuilder::new(OptionKind::Channel, "channel", "Where").required(),
                )
                .option(
                    CommandOptionBuilder::integer("hour", "At this hour, UTC (6 if empty)")
                        .range(0.0, 23.0),
                ),
        )
        .sub_command(SubCommand::new("off", "Stop the daily aya"))
        .sub_command(SubCommand::new("show", "Where and when it is posted"))
        .build()
}

pub fn run(bot: &mut QuranBot, ctx: &Context, command: &CommandData) {
    let answer = match command.sub_command.as_deref().unwrap_or_default() {
        "channel" => {
            let Some(OptionValue::Id(id)) = command.value("channel") else {
                let _ = ctx.reply_ephemeral("Pick a channel.");
                return;
            };
            let hour = command.int("hour").unwrap_or(6);
            let hour = match u8::try_from(hour) {
                Ok(h) if h <= 23 => h,
                _ => {
                    let _ = ctx.reply_ephemeral("Pick an hour from 0 to 23 (UTC).");
                    return;
                }
            };
            bot.daily.channel_name = command
                .resolved
                .channels
                .iter()
                .find(|c| &c.channel_id == id)
                .map(|c| c.name.clone());
            bot.daily.channel = Some(id.clone());
            bot.daily.hour = hour;
            format!(
                "An aya will be posted in {} every day at {hour:02}:00 UTC.",
                bot.daily.label()
            )
        }
        "off" => {
            bot.daily.channel = None;
            bot.daily.channel_name = None;
            "The daily aya is off.".to_owned()
        }
        "show" => {
            let text = match bot.daily.channel {
                Some(_) => format!(
                    "The daily aya goes to {} at {:02}:00 UTC.",
                    bot.daily.label(),
                    bot.daily.hour
                ),
                None => "The daily aya is off.".to_owned(),
            };
            let _ = ctx.reply_ephemeral(text);
            return;
        }
        _ => return,
    };
    if let Err(code) = bot.save() {
        log_info!("daily settings not saved: {code}");
        let _ = ctx.reply_ephemeral("I couldn't save that (my storage is not granted or full).");
        return;
    }
    let _ = ctx.reply_ephemeral(answer);
    events::timer::tick(bot);
}
