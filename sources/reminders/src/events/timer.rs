//! A reminder's timer fired (its tag is the reminder's storage key): post the reminder in its
//! channel, mentioning whoever set it, then forget it. One that came due while the bot was
//! stopped says it is late.

use zaun_bot::messages;
use zaun_bot::prelude::*;

use crate::{Reminders, now, store};

/// How late, in seconds, a reminder may be sent before it says so.
const LATE_SECS: u64 = 120;

pub fn handle(bot: &mut Reminders, tag: &str) {
    bot.armed.remove(tag);
    let Some(r) = store::load(tag) else {
        return;
    };
    let late = now().saturating_sub(r.due);
    let note = if late > LATE_SECS {
        " (late: I was offline when it was due)"
    } else {
        ""
    };
    let body = Reply::new()
        .content(format!(
            "⏰ {}, you asked me to remind you{note}:\n> {}",
            mention::member(&r.member),
            r.text
        ))
        .mention_member(r.member.clone())
        .build();
    if let Err(e) = messages::send(&r.channel, &body, None) {
        log_info!("reminder {tag} not sent to its channel: {}", e.code);
    }
    store::delete(tag);
}
