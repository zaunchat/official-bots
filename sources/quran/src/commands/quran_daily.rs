//! `/quran-daily`: posts an aya every day in a channel, at an hour (UTC) the moderator picks;
//! `off` stops it and `show` says where and when. Offered to members who can manage the
//! community (`default_member_permissions`); the answers are shown only to them.
//!
//! The settings are stored, and the timer for the next aya is set again after each change
//! (`events/timer.rs` posts it).

use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use crate::QuranBot;
use crate::events;

pub const NAME: &str = "quran-daily";
/// The routes of its sub-commands.
pub const CHANNEL: &str = "quran-daily channel";
pub const OFF: &str = "quran-daily off";
pub const SHOW: &str = "quran-daily show";

pub fn definition() -> SlashCommand {
    SlashCommand::new(NAME, "Post an aya every day in a channel")
        .default_member_permissions(Permissions::MANAGE_COMMUNITY.bits())
        .sub_command(
            SubCommand::new("channel", "Post the daily aya in this channel")
                .option(CommandOptionBuilder::channel("channel", "Where").required())
                .option(
                    CommandOptionBuilder::integer("hour", "At this hour, UTC (6 if empty)")
                        .range(0.0, 23.0),
                ),
        )
        .sub_command(SubCommand::new("off", "Stop the daily aya"))
        .sub_command(SubCommand::new("show", "Where and when it is posted"))
}

/// `/quran-daily channel`: where and at what hour.
pub fn channel(bot: &mut QuranBot, ctx: &Context, command: &CommandData) -> HandlerResult {
    let id = command.id("channel").ok_or("Pick a channel.")?.to_owned();
    let hour = command.int("hour").unwrap_or(6);
    let hour = u8::try_from(hour)
        .ok()
        .filter(|h| *h <= 23)
        .ok_or("Pick an hour from 0 to 23 (UTC).")?;
    bot.daily.channel_name = command.channel("channel").map(|c| c.name.clone());
    bot.daily.channel = Some(id);
    bot.daily.hour = hour;
    let answer = format!(
        "An aya will be posted in {} every day at {hour:02}:00 UTC.",
        bot.daily.label()
    );
    save_and_answer(bot, ctx, &answer)
}

/// `/quran-daily off`.
pub fn off(bot: &mut QuranBot, ctx: &Context, _: &CommandData) -> HandlerResult {
    bot.daily.channel = None;
    bot.daily.channel_name = None;
    save_and_answer(bot, ctx, "The daily aya is off.")
}

/// `/quran-daily show`: changes nothing.
pub fn show(bot: &mut QuranBot, ctx: &Context, _: &CommandData) -> HandlerResult {
    let text = match bot.daily.channel {
        Some(_) => format!(
            "The daily aya goes to {} at {:02}:00 UTC.",
            bot.daily.label(),
            bot.daily.hour
        ),
        None => "The daily aya is off.".to_owned(),
    };
    let _ = ctx.reply_ephemeral(text);
    Ok(())
}

/// Saves the changed settings, answers, and sets the timer again.
fn save_and_answer(bot: &mut QuranBot, ctx: &Context, answer: &str) -> HandlerResult {
    if let Err(code) = bot.save() {
        log_info!("daily settings not saved: {code}");
        return Err("I couldn't save that (my storage is not granted or full).".into());
    }
    let _ = ctx.reply_ephemeral(answer);
    events::timer::tick(bot);
    Ok(())
}
