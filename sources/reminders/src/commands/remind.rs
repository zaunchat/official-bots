//! `/remind when text`: sets a reminder. When it is due, the bot posts the text in the channel
//! where it was set, mentioning whoever set it. For everyone; the answer is shown only to
//! whoever asked.

use zaun_bot::prelude::*;
use zaun_bot::types::OptionKind;

use crate::store::{self, Reminder};
use crate::{Reminders, now, when};

pub const NAME: &str = "remind";
/// The most reminders one member may have waiting.
const PER_MEMBER: usize = 25;

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Remind you of something later, in this channel")
        .option(
            CommandOptionBuilder::new(
                OptionKind::String,
                "when",
                "How long from now, like 10m, 2h, 1d or 1h 30m",
            )
            .required()
            .length(1, 40),
        )
        .option(
            CommandOptionBuilder::new(OptionKind::String, "text", "What to remind you of")
                .required()
                .length(1, 1000),
        )
        .build()
}

pub fn run(bot: &mut Reminders, ctx: &Context, command: &CommandData) {
    let secs = match when::parse(command.str("when").unwrap_or("")) {
        Ok(s) => s,
        Err(why) => {
            let _ = ctx.reply_ephemeral(format!("I can't set that reminder: {why}."));
            return;
        }
    };
    let text = command.str("text").unwrap_or("").trim().to_owned();
    if text.is_empty() {
        let _ = ctx.reply_ephemeral("Tell me what to remind you of.");
        return;
    }
    let member = ctx.member.member_id.clone();
    if store::all_keys().len() >= store::TOTAL {
        let _ =
            ctx.reply_ephemeral("This community has too many reminders waiting. Try again later.");
        return;
    }
    if store::mine(&member).len() >= PER_MEMBER {
        let _ = ctx.reply_ephemeral(format!(
            "You already have {PER_MEMBER} reminders waiting. Cancel one with /reminders first."
        ));
        return;
    }
    let reminder = Reminder {
        member,
        channel: ctx.channel_id.clone(),
        text,
        due: now() + secs,
    };
    let key = store::key(&ctx.id);
    if let Err(code) = store::save(&key, &reminder) {
        log_info!("reminder not saved: {code}");
        let _ = ctx.reply_ephemeral(
            "I can't save reminders right now (my storage is full or not granted). Ask the \
             community owner.",
        );
        return;
    }
    bot.arm(&key, reminder.due);
    let _ = ctx.reply_ephemeral(format!(
        "⏰ Got it. I'll remind you here {}.",
        when::say(secs)
    ));
}
