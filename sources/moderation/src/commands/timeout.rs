//! `/timeout`: times a member out for a while (`10m`, `2h`, `1d`, up to 28 days): they can
//! read but not talk. They are told by direct message, and the mod log records it.

use zaun_bot::community;
use zaun_bot::prelude::*;

use super::{TIMEOUT_MEMBERS, member_option, reason, reason_option};
use crate::modlog::{self, ORANGE, entry, reason_line};
use crate::text::refused;
use crate::{Moderation, duration, members, now};

pub const NAME: &str = "timeout";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Time a member out: they can read but not talk")
        .default_member_permissions(TIMEOUT_MEMBERS)
        .option(member_option("Who to time out"))
        .option(
            CommandOptionBuilder::string("duration", "How long, like 10m, 2h or 1d (28d at most)")
                .required()
                .length(1, 40),
        )
        .option(reason_option("Why"))
        .build()
}

pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandData) {
    let Some(target) = members::target(bot, ctx, command) else {
        return;
    };
    let Some(reason) = reason(ctx, command) else {
        return;
    };
    let secs = match duration::parse(command.str("duration").unwrap_or_default()) {
        Ok(s) => s,
        Err(why) => {
            let _ = ctx.reply_ephemeral(format!("How long? {why}."));
            return;
        }
    };
    let until = now() + secs * 1000;
    if let Err(e) = community::timeout(&target.member_id, Some(until), reason.as_deref()) {
        let _ = ctx.reply_ephemeral(refused("time them out", &e, "Timeout members"));
        return;
    }
    bot.timed_out.insert(target.member_id.clone(), now());
    let words = duration::say(secs);
    let because = reason
        .as_deref()
        .map(|r| format!(": {r}"))
        .unwrap_or_default();
    members::notify(
        bot,
        &target.member_id,
        format!("You are timed out for {words}{because}"),
    );
    modlog::post(
        bot,
        entry(
            &format!("Timed out for {words}"),
            ORANGE,
            &[
                ("Member", mention::member(&target.member_id)),
                ("Moderator", mention::member(&ctx.member.member_id)),
                ("Reason", reason_line(reason.as_deref())),
            ],
        ),
    );
    let _ = ctx.reply_ephemeral(format!("Timed out {} for {words}.", target.display_name));
}
