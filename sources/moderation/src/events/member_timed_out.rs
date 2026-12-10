//! A member was timed out, or their timeout ended: the mod log records it, unless the bot did
//! it a moment ago (its command logged it already).

use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;
use zaun_bot::types::MemberTimeout;

use super::OWN_ACTION_MS;
use crate::modlog::{self, GREEN, ORANGE, entry};
use crate::{Moderation, duration};

pub fn handle(bot: &mut Moderation, timeout: &MemberTimeout) {
    let at = now_ms();
    bot.timed_out
        .retain(|_, t| at.saturating_sub(*t) < OWN_ACTION_MS);
    if bot.timed_out.contains_key(&timeout.member_id) {
        return;
    }
    let (title, color) = match timeout.until {
        Some(until) if until > at => (
            format!(
                "Timed out for {}",
                duration::say(until.saturating_sub(at) / 1000)
            ),
            ORANGE,
        ),
        _ => ("Timeout ended".to_owned(), GREEN),
    };
    modlog::post(
        bot,
        entry(
            &title,
            color,
            &[
                ("Member", mention::member(&timeout.member_id)),
                ("By", "someone else, not through me".to_owned()),
            ],
        ),
    );
}
