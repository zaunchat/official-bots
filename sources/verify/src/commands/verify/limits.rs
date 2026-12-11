//! `/verify limits [attempts] [cooldown] [expires]`: how many tries before a cooldown, how long
//! the cooldown lasts, and how long a challenge may be answered. What is left out stays.

use zaun_bot::prelude::*;

use crate::Verify;

/// Option `name` as a number within `lo..=hi`.
fn number(command: &CommandInteraction, name: &str, lo: u32, hi: u32) -> Option<u32> {
    command
        .get::<i64>(name)
        .and_then(|n| u32::try_from(n).ok())
        .map(|n| n.clamp(lo, hi))
}

pub fn run(bot: &mut Verify, _: &Context, command: &CommandInteraction) -> Result {
    let mut s = bot.db.settings();
    if let Some(n) = number(command, "attempts", 1, 10) {
        s.attempts = n;
    }
    if let Some(n) = number(command, "cooldown", 1, 1440) {
        s.cooldown_min = n;
    }
    if let Some(n) = number(command, "expires", 1, 60) {
        s.expires_min = n;
    }
    bot.db.save_settings(&s)?;
    super::tell(
        command,
        format!(
            "Members get {} tries, then wait {} minutes; a challenge lasts {} minutes.",
            s.attempts, s.cooldown_min, s.expires_min
        ),
    )
}
