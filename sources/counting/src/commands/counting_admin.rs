//! `/counting-admin`: picks the counting channel, resets the count, sets it by hand, or turns
//! counting off. Offered to members who can manage messages (`default_member_permissions`).
//!
//! The moderator gets a private answer; the counting channel gets a short notice, deleted
//! again after a few seconds. Each sub-command has its own handler (routed in `mod.rs`).

use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use crate::Counting;

pub const NAME: &str = "counting-admin";
/// The highest count a moderator may set.
const MAX_SET: u64 = 1_000_000_000_000;

pub fn definition() -> SlashCommand {
    SlashCommand::new(NAME, "Set up the counting game")
        // Who sees the command at first (the owner can change it).
        .needs(Permissions::MANAGE_MESSAGES)
        .sub_command(
            SubCommand::new("set-channel", "Count in this channel").option(
                CommandOptionBuilder::channel("channel", "The counting channel").required(),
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
}

/// What a sub-command did: the private answer, and the notice for the counting channel.
struct Done {
    answer: String,
    notice: Option<String>,
}

/// Saves the game, answers the moderator and posts the notice.
fn finish(bot: &mut Counting, ctx: &Context, done: Done) -> HandlerResult {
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
        return Ok(());
    };
    if let Err(e) = bot.notices.post(&channel, text) {
        let _ = ctx.followup(
            Reply::from(format!(
                "I couldn't post in {} ({}). Check that I can see it and send messages there.",
                bot.game.channel_label(),
                e.code
            ))
            .ephemeral(),
        );
    }
    Ok(())
}

pub fn set_channel(bot: &mut Counting, ctx: &Context, cmd: &CommandData) -> HandlerResult {
    let id = cmd.id("channel").ok_or("Pick a channel.")?;
    let game = &mut bot.game;
    game.channel_name = cmd.channel("channel").map(|c| c.name.clone());
    game.channel = Some(id.to_owned());
    let done = Done {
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
    };
    finish(bot, ctx, done)
}

pub fn reset(bot: &mut Counting, ctx: &Context, _: &CommandData) -> HandlerResult {
    let was = bot.game.count;
    bot.game.restart();
    let done = Done {
        answer: format!("The count was **{was}**; it starts again from 1."),
        notice: Some(format!(
            "{} reset the count (it was **{was}**). Start again from **1**.",
            mention::member(&ctx.member.member_id)
        )),
    };
    finish(bot, ctx, done)
}

pub fn set_count(bot: &mut Counting, ctx: &Context, cmd: &CommandData) -> HandlerResult {
    let count = cmd
        .get::<u64>("count")
        .filter(|&n| n <= MAX_SET)
        .ok_or_else(|| format!("Pick a count from 0 to {MAX_SET}."))?;
    bot.game.set_count(count);
    let done = Done {
        answer: format!("The count is **{count}** now."),
        notice: Some(format!(
            "{} set the count to **{count}**. The next number is **{}**.",
            mention::member(&ctx.member.member_id),
            bot.game.next()
        )),
    };
    finish(bot, ctx, done)
}

pub fn off(bot: &mut Counting, ctx: &Context, _: &CommandData) -> HandlerResult {
    let label = bot.game.channel_label();
    bot.game.channel = None;
    bot.game.channel_name = None;
    let done = Done {
        answer: format!(
            "Counting in {label} is off. The count (**{}**) and the best (**{}**) are kept.",
            bot.game.count, bot.game.best
        ),
        notice: None,
    };
    finish(bot, ctx, done)
}
