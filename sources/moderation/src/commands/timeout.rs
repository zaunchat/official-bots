//! `/timeout`: times a member out for a while (`10m`, `2h`, `1d`, up to 28 days): they can
//! read but not talk. They are told by direct message, and the mod log records it.

use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;

use super::{member_option, reason, reason_option, tell};
use crate::modlog::{self, ORANGE, entry, reason_line};
use crate::text::refused;
use crate::{Moderation, duration, members};

pub const NAME: &str = "timeout";

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Time a member out: they can read but not talk")
        .needs(Permissions::TIMEOUT_MEMBERS)
        .option(member_option("Who to time out"))
        .option(
            CreateCommandOption::string("duration", "How long, like 10m, 2h or 1d (28d at most)")
                .required()
                .length(1, 40),
        )
        .option(reason_option("Why"))
}

pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandInteraction) -> Result {
    let target = members::target(bot, ctx, command)?;
    let reason = reason(command)?;
    let secs = duration::parse(command.option("duration").string().unwrap_or_default())
        .map_err(|why| format!("How long? {why}."))?;
    let until = now_ms() + secs * 1000;
    target
        .timeout(Some(until), reason.as_deref())
        .map_err(|e| refused("time them out", &e, "Timeout members"))?;
    bot.timed_out.insert(target.member_id.clone(), now_ms());
    let words = duration::say(secs);
    let because = reason
        .as_deref()
        .map(|r| format!(": {r}"))
        .unwrap_or_default();
    members::notify(
        bot,
        &target,
        format!("You are timed out for {words}{because}"),
    );
    modlog::post(
        bot,
        entry(
            &format!("Timed out for {words}"),
            ORANGE,
            &[
                ("Member", mention::member(&target.member_id)),
                ("Moderator", mention::member(&command.member().member_id)),
                ("Reason", reason_line(reason.as_deref())),
            ],
        ),
    );
    let _ = tell(
        command,
        format!("Timed out {} for {words}.", target.display_name),
    );
    Ok(())
}
