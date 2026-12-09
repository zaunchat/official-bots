//! `/warn`: warns a member, with a reason that is kept with the warning. The member is told by
//! direct message (when the owner turned that on) and the mod log records it.
//!
//! With escalation on (`/mod-settings escalation`), every so many warnings also time the
//! member out.

use zaun_bot::community;
use zaun_bot::prelude::*;

use super::{TIMEOUT_MEMBERS, member_option, reason_option};
use crate::modlog::{self, ORANGE, YELLOW, entry, reason_line};
use crate::settings::{self, Warnings};
use crate::text::refused;
use crate::{Moderation, duration, members, now, store};

pub const NAME: &str = "warn";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Warn a member; the warning is kept")
        .default_member_permissions(TIMEOUT_MEMBERS)
        .option(member_option("Who to warn"))
        .option(reason_option("Why (kept with the warning)").required())
        .build()
}

pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandData) {
    let Some(target) = members::target(bot, ctx, command) else {
        return;
    };
    let reason = match settings::check_reason(command.str("reason")) {
        Ok(Some(r)) => r,
        Ok(None) => {
            let _ = ctx.reply_ephemeral("Say why: the reason is kept with the warning.");
            return;
        }
        Err(why) => {
            let _ = ctx.reply_ephemeral(format!("I can't use that reason: {why}."));
            return;
        }
    };
    let key = store::warnings(&target.member_id);
    let mut warns: Warnings = store::load(&key).unwrap_or_default();
    let number = warns.add(&reason, &ctx.member.member_id, now());
    if let Err(code) = store::save(&key, &warns) {
        log_info!("warning not saved: {code}");
        let _ =
            ctx.reply_ephemeral("I couldn't save the warning (my storage is full or not granted).");
        return;
    }
    let count = warns.list.len();
    let told = members::notify(
        bot,
        &target.member_id,
        format!("You got a warning from the moderators: {reason}"),
    );
    modlog::post(
        bot,
        entry(
            "Warned",
            YELLOW,
            &[
                ("Member", mention::member(&target.member_id)),
                ("Moderator", mention::member(&ctx.member.member_id)),
                ("Reason", reason_line(Some(&reason))),
                ("Warnings", count.to_string()),
            ],
        ),
    );
    let mut answer = format!(
        "Warned {} (warning #{number}; {count} in all).",
        target.display_name
    );
    if bot.settings.notify && !told {
        answer.push_str(
            " I couldn't tell them by direct message (they may have turned off messages from bots).",
        );
    }
    if settings::escalates(count, bot.settings.escalate_at) {
        answer.push(' ');
        answer.push_str(&escalate(bot, &target, count));
    }
    let _ = ctx.reply_ephemeral(answer);
}

/// Times a member out for reaching `count` warnings. Says what happened.
fn escalate(bot: &mut Moderation, target: &Member, count: usize) -> String {
    let secs = bot.settings.escalate_secs;
    let until = now() + secs * 1000;
    let reason = format!("{count} warnings");
    match community::timeout(&target.member_id, Some(until), Some(&reason)) {
        Ok(()) => {
            bot.timed_out.insert(target.member_id.clone(), now());
            members::notify(
                bot,
                &target.member_id,
                format!(
                    "You are timed out for {} after {count} warnings.",
                    duration::say(secs)
                ),
            );
            modlog::post(
                bot,
                entry(
                    &format!("Timed out for {}", duration::say(secs)),
                    ORANGE,
                    &[
                        ("Member", mention::member(&target.member_id)),
                        ("Moderator", "me, for the warnings".to_owned()),
                        ("Reason", reason),
                    ],
                ),
            );
            format!(
                "That is {count} warnings: they are timed out for {}.",
                duration::say(secs)
            )
        }
        Err(e) => refused("time them out for the warnings", &e, "Timeout members"),
    }
}
