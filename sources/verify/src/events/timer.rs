//! Timers. At start, the kicks and the cleanup kept in storage are armed again. `kick:<member>`:
//! the time to verify is up, so the member is kicked if they still lack the Verified role (and
//! kicks are still on). `sweep`, every minute: expired challenges (and their pictures) and old
//! tries are deleted, and the staff hear when raid mode ends.

use std::time::Duration;

use zaun_bot::prelude::*;

use crate::store::RaidState;
use crate::{Verify, clock, staff_log, verifying};

/// The cleanup's timer.
pub const SWEEP: &str = "sweep";

/// Re-arms what was pending before the bot stopped, and the cleanup.
pub fn start(bot: &mut Verify, ctx: &Context) {
    if let Err(e) = bot.timers.restore() {
        ctx.log().info(format!("timers not restored: {}", e.code));
    }
    if let Err(e) = bot.timers.repeat(SWEEP, Duration::from_secs(60), "") {
        ctx.log().info(format!("cleanup not scheduled: {}", e.code));
    }
}

pub fn handle(bot: &mut Verify, ctx: &Context, id: u64, tag: &str) {
    let Some(fired) = bot.timers.fired(id, tag) else {
        return;
    };
    if fired.name == SWEEP {
        sweep(bot, ctx);
    } else if let Some(member) = fired.name.strip_prefix("kick:") {
        kick(bot, ctx, member);
    }
}

/// Kicks member `id` if they are still here, unverified, and kicks are on.
pub fn kick(bot: &mut Verify, ctx: &Context, id: &str) {
    let s = bot.db.settings();
    let (Some(minutes), Some(role)) = (s.kick_after_min, s.role.as_deref()) else {
        return;
    };
    let member = match ctx.community().members().fetch(id) {
        Ok(m) => m,
        Err(e) => {
            if e.code != "NOT_FOUND" {
                ctx.log()
                    .info(format!("member not read before a kick: {}", e.code));
            }
            verifying::finish(bot, ctx, id);
            return;
        }
    };
    if member.is_bot() || member.has_role(role) {
        return;
    }
    let reason = format!("Not verified within {minutes} minutes of joining");
    match member.kick(Some(&reason)) {
        Ok(()) => {
            verifying::finish(bot, ctx, id);
            staff_log::note(
                &bot.db,
                ctx,
                staff_log::BAD,
                "Kicked",
                &format!(
                    "{} ({}) didn't verify within {minutes} minutes.",
                    member.display_name,
                    mention::member(id)
                ),
            );
        }
        Err(e) => ctx.log().info(format!("kick refused: {}", e.code)),
    }
}

/// Deletes expired challenges and tries, and ends raid mode when its time is up.
pub fn sweep(bot: &mut Verify, ctx: &Context) {
    let now = clock::now_ms();
    for id in bot.db.pending_members() {
        if bot.db.pending(&id).is_none_or(|p| p.expires_at <= now) {
            verifying::drop_pending(bot, ctx, &id);
            bot.db.drop_pending(&id);
        }
    }
    for id in bot.db.tries_members() {
        if bot.db.tries(&id).expires_at <= now {
            bot.db.drop_tries(&id);
        }
    }
    let raid = bot.db.raid();
    if raid.until != 0 && raid.until <= now {
        bot.db.save_raid(RaidState::default());
        staff_log::note(
            &bot.db,
            ctx,
            staff_log::GOOD,
            "Raid mode off",
            "Joins calmed down: new members get the usual challenge again.",
        );
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::testing;
    use zaun_bot::types::HostError;

    use super::*;
    use crate::challenge::{Kind, Tries};
    use crate::events::{member_joined, member_left};
    use crate::raid::RaidRule;
    use crate::store::Pending;
    use crate::testkit::{Kit, LOG, ROLE, ctx, member, named};

    const T0: u64 = 2_000_000_000;
    const KICK: &str = "~timers:kick:M1";

    fn kit_with_kicks() -> Kit {
        Kit::ready(T0, |s| s.kick_after_min = Some(15))
    }

    fn fire(kit: &mut Kit, tag: &str) {
        let id = kit.timer_id(tag);
        handle(&mut kit.bot, &ctx(), id, tag);
    }

    #[test]
    fn a_join_starts_the_time_to_verify_once() {
        let mut kit = kit_with_kicks();
        let m = member("M1", &[]);
        member_joined::handle(&mut kit.bot, &ctx(), &m);
        assert_eq!(kit.armed(), [KICK]);
        assert_eq!(kit.timers.borrow().armed[0].ms, 15 * 60_000);
        // Handed over again a minute later: the same deadline, one timer.
        crate::clock::set(T0 + 60_000);
        member_joined::handle(&mut kit.bot, &ctx(), &m);
        assert_eq!(kit.armed(), [KICK]);
        assert_eq!(kit.timers.borrow().armed[0].ms, 14 * 60_000);
        // Bots, verified members, and a bot without kicks start nothing.
        let mut bot = member("B", &[]);
        bot.bot_id = Some("X".to_owned());
        member_joined::handle(&mut kit.bot, &ctx(), &bot);
        member_joined::handle(&mut kit.bot, &ctx(), &member("M2", &[ROLE]));
        assert_eq!(kit.armed(), [KICK]);
        let mut plain = Kit::ready(T0, |_| {});
        member_joined::handle(&mut plain.bot, &ctx(), &member("M1", &[]));
        assert!(plain.armed().is_empty());
    }

    #[test]
    fn the_kick_happens_only_to_members_still_unverified() {
        let mut kit = kit_with_kicks();
        member_joined::handle(&mut kit.bot, &ctx(), &member("M1", &[]));
        let _ = testing::calls();
        testing::answer(
            "community.get_member",
            Ok::<Member, HostError>(member("M1", &[])),
        );
        fire(&mut kit, KICK);
        let calls = testing::calls();
        let kicks = named(&calls, "community.kick");
        assert_eq!(kicks.len(), 1);
        assert_eq!(kicks[0].args[0], "\"M1\"");
        assert!(kicks[0].args[1].contains("Not verified within 15 minutes"));
        assert!(named(&calls, "messages.send")[0].args[0] == format!("{LOG:?}"));

        // Verified in the meantime: no kick.
        member_joined::handle(&mut kit.bot, &ctx(), &member("M1", &[]));
        testing::answer(
            "community.get_member",
            Ok::<Member, HostError>(member("M1", &[ROLE])),
        );
        fire(&mut kit, KICK);
        assert!(named(&testing::calls(), "community.kick").is_empty());

        // Gone already (the fake host answers NOT_FOUND): nothing.
        member_joined::handle(&mut kit.bot, &ctx(), &member("M1", &[]));
        fire(&mut kit, KICK);
        assert!(named(&testing::calls(), "community.kick").is_empty());
    }

    #[test]
    fn kicks_turned_off_since_do_nothing() {
        let mut kit = kit_with_kicks();
        member_joined::handle(&mut kit.bot, &ctx(), &member("M1", &[]));
        let mut s = kit.bot.db.settings();
        s.kick_after_min = None;
        kit.bot.db.save_settings(&s).unwrap();
        let _ = testing::calls();
        fire(&mut kit, KICK);
        let calls = testing::calls();
        assert!(named(&calls, "community.get_member").is_empty());
        assert!(named(&calls, "community.kick").is_empty());
    }

    #[test]
    fn verifying_or_leaving_calls_the_kick_off_and_forgets_the_member() {
        let mut kit = kit_with_kicks();
        member_joined::handle(&mut kit.bot, &ctx(), &member("M1", &[]));
        let p = Pending {
            kind: Kind::Captcha,
            answer: "AC3K9".to_owned(),
            expires_at: T0 + 1,
            message: Some(("PANEL".to_owned(), "PIC".to_owned())),
        };
        kit.bot.db.save_pending("M1", &p).unwrap();
        kit.bot.db.save_tries(
            "M1",
            &Tries {
                failed: 1,
                cooldown_until: 0,
                expires_at: T0 + 9,
            },
        );
        let _ = testing::calls();
        member_left::handle(&mut kit.bot, &ctx(), "M1");
        assert!(kit.armed().is_empty());
        assert!(kit.bot.db.pending("M1").is_none());
        assert_eq!(kit.bot.db.tries("M1"), Tries::default());
        assert_eq!(
            named(&testing::calls(), "messages.delete")[0].args[1],
            "\"PIC\""
        );
        // Nothing about them is left in storage.
        let left: Vec<String> = kit.memory.dump().into_iter().map(|(k, _)| k).collect();
        assert!(left.iter().all(|k| !k.contains("M1")), "{left:?}");
    }

    #[test]
    fn a_restart_arms_the_kicks_and_the_cleanup_again() {
        let mut kit = kit_with_kicks();
        member_joined::handle(&mut kit.bot, &ctx(), &member("M1", &[]));
        start(&mut kit.bot, &ctx());
        kit.restart();
        assert!(kit.armed().is_empty());
        start(&mut kit.bot, &ctx());
        let mut armed = kit.armed();
        armed.sort();
        assert_eq!(armed, [KICK, "~timers:sweep"]);
        testing::answer(
            "community.get_member",
            Ok::<Member, HostError>(member("M1", &[])),
        );
        fire(&mut kit, KICK);
        assert_eq!(named(&testing::calls(), "community.kick").len(), 1);
    }

    #[test]
    fn the_cleanup_deletes_what_expired_and_ends_raid_mode() {
        let mut kit = Kit::ready(T0, |_| {});
        let old = Pending {
            kind: Kind::Captcha,
            answer: "X".to_owned(),
            expires_at: T0 - 1,
            message: Some(("PANEL".to_owned(), "OLD".to_owned())),
        };
        let fresh = Pending {
            expires_at: T0 + 60_000,
            message: None,
            ..old.clone()
        };
        kit.bot.db.save_pending("OLD", &old).unwrap();
        kit.bot.db.save_pending("NEW", &fresh).unwrap();
        kit.bot.db.save_tries(
            "A",
            &Tries {
                failed: 1,
                cooldown_until: 0,
                expires_at: T0,
            },
        );
        kit.bot.db.save_tries(
            "B",
            &Tries {
                failed: 1,
                cooldown_until: 0,
                expires_at: T0 + 1,
            },
        );
        kit.bot.db.save_raid(RaidState { until: T0 - 5 });
        let _ = testing::calls();
        sweep(&mut kit.bot, &ctx());
        let calls = testing::calls();
        assert_eq!(kit.bot.db.pending_members(), ["NEW"]);
        assert_eq!(kit.bot.db.tries_members(), ["B"]);
        assert_eq!(named(&calls, "messages.delete")[0].args[1], "\"OLD\"");
        assert!(named(&calls, "messages.send")[0].args[1].contains("Raid mode off"));
        assert_eq!(kit.bot.db.raid().until, 0);
        // Once: the next sweep says nothing.
        sweep(&mut kit.bot, &ctx());
        assert!(named(&testing::calls(), "messages.send").is_empty());
    }

    #[test]
    fn a_burst_of_joins_turns_raid_mode_on_and_a_restart_keeps_it() {
        let rule = RaidRule {
            joins: 3,
            window_s: 60,
            duration_s: 600,
        };
        let mut kit = Kit::ready(T0, |s| s.raid = Some(rule));
        for (i, id) in ["A", "B"].iter().enumerate() {
            crate::clock::set(T0 + i as u64 * 1000);
            member_joined::handle(&mut kit.bot, &ctx(), &member(id, &[]));
        }
        assert!(!kit.bot.raid_on());
        // An old join handed over again doesn't count.
        let mut old = member("OLD", &[]);
        old.joined_at = T0 - member_joined::STALE_MS - 1;
        member_joined::handle(&mut kit.bot, &ctx(), &old);
        assert!(!kit.bot.raid_on());
        assert!(named(&testing::calls(), "messages.send").is_empty());
        member_joined::handle(&mut kit.bot, &ctx(), &member("C", &[]));
        assert!(kit.bot.raid_on());
        let calls = testing::calls();
        assert!(named(&calls, "messages.send")[0].args[1].contains("Raid mode on"));
        assert_eq!(kit.bot.db.raid().until, T0 + 1000 + 600_000);
        kit.restart();
        assert!(kit.bot.raid_on());
        // Detection off: no raid however many join.
        let mut calm = Kit::ready(T0, |s| s.raid = None);
        for id in ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K"] {
            member_joined::handle(&mut calm.bot, &ctx(), &member(id, &[]));
        }
        assert!(!calm.bot.raid_on());
    }
}
