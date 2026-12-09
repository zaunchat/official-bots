//! `/counting-admin`: picks the counting channel, resets the count, sets it by hand, or turns
//! counting off. Offered to members who can manage messages (`default_member_permissions`).
//!
//! The moderator gets a private answer; the counting channel gets a short notice, deleted
//! again after a few seconds.

use zaun_bot::prelude::*;
use zaun_bot::types::{OptionKind, OptionValue};

use crate::Counting;

pub const NAME: &str = "counting-admin";
/// `MANAGE_MESSAGES`: who sees the command at first (the owner can change it).
const MANAGE_MESSAGES: u64 = 1 << 18;
/// The highest count a moderator may set.
const MAX_SET: i64 = 1_000_000_000_000;

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Set up the counting game")
        .default_member_permissions(MANAGE_MESSAGES)
        .sub_command(
            SubCommand::new("set-channel", "Count in this channel").option(
                CommandOptionBuilder::new(OptionKind::Channel, "channel", "The counting channel")
                    .required(),
            ),
        )
        .sub_command(SubCommand::new("reset", "Start the count again from 1"))
        .sub_command(
            SubCommand::new("set-count", "Set the count by hand, to repair it").option(
                CommandOptionBuilder::integer("count", "The count; the next number is one more")
                    .required()
                    .range(0.0, 1e12),
            ),
        )
        .sub_command(SubCommand::new(
            "off",
            "Stop counting (the count and the best are kept)",
        ))
        .build()
}

/// What a sub-command did: the private answer, and the notice for the counting channel.
struct Done {
    answer: String,
    notice: Option<String>,
}

pub fn run(bot: &mut Counting, ctx: &Context, command: &CommandData) {
    let done = match command.sub_command.as_deref().unwrap_or_default() {
        "set-channel" => set_channel(bot, command),
        "reset" => Ok(reset(bot, ctx)),
        "set-count" => set_count(bot, ctx, command),
        "off" => Ok(off(bot)),
        _ => return,
    };
    let done = match done {
        Ok(done) => done,
        Err(problem) => {
            let _ = ctx.reply_ephemeral(problem);
            return;
        }
    };
    let answer = match bot.save() {
        Ok(()) => done.answer,
        // Without storage (not granted, or full) the change holds only until a restart.
        Err(code) => format!(
            "{}\n\nI couldn't save this ({code}), so I'll forget it when I restart. The \
             community's owner can check my storage under Community settings → Bots.",
            done.answer
        ),
    };
    let _ = ctx.reply_ephemeral(answer);
    let (Some(text), Some(channel)) = (done.notice, bot.game.channel.clone()) else {
        return;
    };
    if let Err(e) = bot.notices.post(&channel, text) {
        let _ = ctx.followup(
            Reply::new()
                .content(format!(
                    "I couldn't post in {} ({}). Check that I can see it and send messages there.",
                    bot.game.channel_label(),
                    e.code
                ))
                .ephemeral(),
        );
    }
}

fn set_channel(bot: &mut Counting, command: &CommandData) -> Result<Done, String> {
    let Some(OptionValue::Id(id)) = command.value("channel") else {
        return Err("Pick a channel.".to_owned());
    };
    let game = &mut bot.game;
    game.channel_name = command
        .resolved
        .channels
        .iter()
        .find(|c| &c.channel_id == id)
        .map(|c| c.name.clone());
    game.channel = Some(id.clone());
    Ok(Done {
        answer: format!(
            "Counting happens in {} now. The count is **{}**.",
            game.channel_label(),
            game.count
        ),
        notice: Some(format!(
            "Counting happens here! One number at a time, one more than the last. The next \
             number is **{}**.",
            game.next()
        )),
    })
}

fn reset(bot: &mut Counting, ctx: &Context) -> Done {
    let was = bot.game.count;
    bot.game.restart();
    Done {
        answer: format!("The count was **{was}**; it starts again from 1."),
        notice: Some(format!(
            "{} reset the count (it was **{was}**). Start again from **1**.",
            mention::member(&ctx.member.member_id)
        )),
    }
}

fn set_count(bot: &mut Counting, ctx: &Context, command: &CommandData) -> Result<Done, String> {
    let n = command.int("count").unwrap_or(-1);
    let Ok(count) = u64::try_from(n) else {
        return Err(format!("Pick a count from 0 to {MAX_SET}."));
    };
    if n > MAX_SET {
        return Err(format!("Pick a count from 0 to {MAX_SET}."));
    }
    bot.game.set_count(count);
    Ok(Done {
        answer: format!("The count is **{count}** now."),
        notice: Some(format!(
            "{} set the count to **{count}**. The next number is **{}**.",
            mention::member(&ctx.member.member_id),
            bot.game.next()
        )),
    })
}

fn off(bot: &mut Counting) -> Done {
    let label = bot.game.channel_label();
    bot.game.channel = None;
    bot.game.channel_name = None;
    Done {
        answer: format!(
            "Counting in {label} is off. The count (**{}**) and the best (**{}**) are kept.",
            bot.game.count, bot.game.best
        ),
        notice: None,
    }
}
