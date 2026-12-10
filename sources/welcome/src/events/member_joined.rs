//! Someone joined the community: welcome them in the welcome channel, and send them the
//! direct message when the owner wrote one. Bots are never welcomed, and neither is a join
//! the host hands over late or again (zaun-host 0.9.0 replayed old events on restart).

use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;

/// A join older than this when it arrives is not welcomed (ms).
pub const STALE_MS: u64 = 10 * 60 * 1_000;

/// Whether a join at `joined_at` is still news at `now` (ms).
#[must_use]
pub const fn fresh(joined_at: u64, now: u64) -> bool {
    now.saturating_sub(joined_at) <= STALE_MS
}

use crate::{Welcome, settings};

pub fn handle(bot: &Welcome, ctx: &EventContext, member: &Member) {
    if member.is_bot() || !bot.settings.active() {
        return;
    }
    if !fresh(member.joined_at, now_ms()) {
        log_info!("an old join of {} was not welcomed again", member.member_id);
        return;
    }
    if let Some(channel) = bot.settings.channel.as_deref()
        && let Err(e) = ctx.send(
            channel,
            bot.channel_welcome(&member.member_id, &member.display_name),
        )
    {
        log_info!("no channel welcome for {}: {}", member.member_id, e.code);
    }
    if let Some(dm) = bot.settings.dm.as_deref() {
        let (text, _) = settings::fill(dm, &member.display_name, &member.display_name);
        // A member who turned off messages from bots is left alone.
        if let Err(e) = member.send(text) {
            log_info!("no welcome DM for {}: {}", member.member_id, e.code);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_recent_join_is_welcomed() {
        assert!(fresh(1_000, 1_000));
        assert!(fresh(1_000, 1_000 + STALE_MS));
        assert!(!fresh(1_000, 1_001 + STALE_MS));
        // A clock a little behind the host's is no reason to stay quiet.
        assert!(fresh(5_000, 1_000));
    }
}
