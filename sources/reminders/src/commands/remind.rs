//! `/remind when text`: sets a reminder. When it is due, the bot posts the text in the channel
//! where it was set, mentioning whoever set it. For everyone; the answer is shown only to
//! whoever asked.

use zaun_bot::framework::{HandlerResult, ensure};
use zaun_bot::prelude::*;

use crate::store::{self, Reminder};
use crate::{Reminders, now, when};

pub const NAME: &str = "remind";
/// The most reminders one member may have waiting.
const PER_MEMBER: usize = 25;
/// The answer when storage refuses a new reminder.
const NOT_SAVED: &str = "I can't save reminders right now (my storage is full or not granted). \
                         Ask the community owner.";

pub fn definition() -> SlashCommand {
    SlashCommand::new(NAME, "Remind you of something later, in this channel")
        .option(
            CommandOptionBuilder::string("when", "How long from now, like 10m, 2h, 1d or 1h 30m")
                .required()
                .length(1, 40),
        )
        .option(
            CommandOptionBuilder::string("text", "What to remind you of")
                .required()
                .length(1, 1000),
        )
}

pub fn run(bot: &mut Reminders, ctx: &Context, command: &CommandData) -> HandlerResult {
    let secs = when::parse(command.str("when").unwrap_or(""))
        .map_err(|why| format!("I can't set that reminder: {why}."))?;
    let text = command.str("text").unwrap_or("").trim().to_owned();
    ensure(!text.is_empty(), "Tell me what to remind you of.")?;
    let member = ctx.member.member_id.clone();
    ensure(
        store::all_keys().len() < store::TOTAL,
        "This community has too many reminders waiting. Try again later.",
    )?;
    ensure(
        store::mine(&member).len() < PER_MEMBER,
        &format!(
            "You already have {PER_MEMBER} reminders waiting. Cancel one with /reminders first."
        ),
    )?;
    let reminder = Reminder {
        member,
        channel: ctx.channel_id.clone(),
        text,
        due: now() + secs,
    };
    let key = store::key(&ctx.id);
    if let Err(code) = store::save(&key, &reminder) {
        log_info!("reminder not saved: {code}");
        return Err(NOT_SAVED.into());
    }
    bot.arm(&key, reminder.due);
    let _ = ctx.reply_ephemeral(format!(
        "⏰ Got it. I'll remind you here {}.",
        when::say(secs)
    ));
    Ok(())
}
