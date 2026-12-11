//! The member a moderation command acts on: who the moderator picked, whether the moderator
//! may act on them (checked the way the host would, see `rank.rs`), and telling them by direct
//! message what was done.

use zaun_bot::framework::BotError;
use zaun_bot::prelude::*;

use crate::{Moderation, rank};

/// The member the `member` option names: the command's resolved copy, or the host's.
///
/// # Errors
/// "Pick a member." when there is none.
pub fn picked(command: &CommandInteraction) -> Result<Member, BotError> {
    command
        .option("member")
        .member()
        .map_err(|_| "Pick a member.".into())
}

/// The member named by the `member` option, once the moderator may act on them (checked
/// against the community's roles).
///
/// # Errors
/// Why the moderator may not, for them to read.
pub fn target(
    bot: &Moderation,
    ctx: &Context,
    command: &CommandInteraction,
) -> Result<Member, BotError> {
    let target = picked(command)?;
    rank::check(
        (&command.member().member_id, &command.member().role_ids),
        (&target.member_id, &target.role_ids),
        bot.settings.owner.as_deref(),
        ctx.me().map(|me| me.member_id.as_str()),
        &ctx.community().roles().fetch_all().unwrap_or_default(),
    )
    .map_err(|why| why.say(bot.settings.owner.is_some()))?;
    Ok(target)
}

/// Tells a member by direct message, when the owner turned that on. Whether it arrived.
pub fn notify(bot: &Moderation, member: &Member, text: String) -> bool {
    if !bot.settings.notify {
        return false;
    }
    match member.send(text) {
        Ok(_) => true,
        Err(e) => {
            log_info!("no direct message to {}: {}", member.member_id, e.code);
            false
        }
    }
}
