//! `/verify raid joins [window] [duration]`: how many joins within how many seconds count as a
//! raid, and how long raid mode then lasts; 0 joins turns detection off (and ends a raid).

use zaun_bot::prelude::*;

use crate::Verify;
use crate::raid::RaidRule;
use crate::store::RaidState;

pub fn run(bot: &mut Verify, _: &Context, command: &CommandInteraction) -> Result {
    let get = |name: &str| command.get::<i64>(name).and_then(|n| u32::try_from(n).ok());
    let mut s = bot.db.settings();
    let joins = get("joins").unwrap_or(0);
    if joins == 0 {
        s.raid = None;
        bot.db.save_settings(&s)?;
        bot.db.save_raid(RaidState::default());
        return super::tell(command, "Raid detection is off.");
    }
    let old = s.raid.unwrap_or_default();
    let rule = RaidRule {
        joins: joins.max(2),
        window_s: get("window").unwrap_or(old.window_s).clamp(10, 3600),
        duration_s: get("duration").map_or(old.duration_s, |m| m.clamp(1, 1440) * 60),
    };
    s.raid = Some(rule);
    bot.db.save_settings(&s)?;
    super::tell(
        command,
        format!(
            "{} joins within {} seconds turn raid mode on for {} minutes: **Verify** then asks \
             everyone for the picture code, with at most 2 tries.",
            rule.joins,
            rule.window_s,
            rule.duration_s / 60
        ),
    )
}
