//! Someone joined. Their join counts toward raid detection (many joins at once turn raid mode
//! on and tell the staff), and when the staff turned kicks on, the time they have to verify
//! starts. A join the host hands over late or again (after a restart) is not counted twice:
//! old joins don't count toward a raid, and the kick's time comes from when they joined.

use std::time::Duration;

use zaun_bot::prelude::*;

use crate::raid::Verdict;
use crate::store::RaidState;
use crate::{Verify, clock, staff_log, verifying};

/// A join older than this when it arrives does not count toward a raid (ms).
pub const STALE_MS: u64 = 10 * 60 * 1_000;

/// A raid's end is written again only when it moves by more than this (ms).
const EXTEND_STEP_MS: u64 = 60 * 1_000;

pub fn handle(bot: &mut Verify, ctx: &Context, member: &Member) {
    if member.is_bot() {
        return;
    }
    let s = bot.db.settings();
    let Some(role) = s.role.as_deref() else {
        return;
    };
    if member.has_role(role) {
        return;
    }
    let now = clock::now_ms();
    let fresh = now.saturating_sub(member.joined_at) <= STALE_MS;
    if fresh && let Some(rule) = s.raid {
        let state = bot.db.raid();
        match bot.joins.join(&rule, now, state.until) {
            Verdict::Starts(until) => {
                bot.db.save_raid(RaidState { until });
                staff_log::note(
                    &bot.db,
                    ctx,
                    staff_log::WARN,
                    "Raid mode on",
                    &format!(
                        "{} members joined within {} seconds. Until it calms down, **Verify** \
                         asks everyone for the picture code, with at most 2 tries (**Another \
                         kind of challenge** stays open).",
                        rule.joins, rule.window_s
                    ),
                );
            }
            Verdict::Extends(until) if until > state.until + EXTEND_STEP_MS => {
                bot.db.save_raid(RaidState { until });
            }
            Verdict::Extends(_) | Verdict::Calm => {}
        }
    }
    if let Some(minutes) = s.kick_after_min {
        let due = member.joined_at + u64::from(minutes) * 60_000;
        let delay = Duration::from_millis(due.saturating_sub(now).max(1_000));
        let name = verifying::kick_timer(&member.member_id);
        if let Err(e) = bot.timers.schedule(&name, delay, "") {
            ctx.log().info(format!("kick timer not set: {}", e.code));
        }
    }
}
