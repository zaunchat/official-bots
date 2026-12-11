//! A reminder's timer fired (its tag is the reminder's storage key): post the reminder in its
//! channel, mentioning whoever set it, then forget it. One that came due while the bot was
//! stopped says it is late.

use zaun_bot::prelude::*;

use crate::{Reminders, now, store};

/// How late, in seconds, a reminder may be sent before it says so.
const LATE_SECS: u64 = 120;

pub fn handle(bot: &mut Reminders, ctx: &Context, tag: &str) {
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
    let message = CreateMessage::new()
        .content(format!(
            "⏰ {}, you asked me to remind you{note}:\n> {}",
            mention::member(&r.member),
            r.text
        ))
        .mention_member(r.member.clone());
    if let Err(e) = ctx.send(&r.channel, message) {
        log_info!("reminder {tag} not sent to its channel: {}", e.code);
    }
    store::delete(tag);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::testing;
    use zaun_bot::types::HostError;

    use super::*;

    fn stored(due: u64) {
        let json = format!(r#"{{"member":"m1","channel":"c1","text":"tea","due":{due}}}"#);
        testing::answer("storage.get", Ok::<_, HostError>(Some(json.into_bytes())));
    }

    /// A due reminder goes to its channel, mentioning its member, and is then deleted; one
    /// that came due while the bot was stopped says so.
    #[test]
    fn a_due_reminder_is_sent_then_forgotten() {
        for (due, late) in [(now(), false), (now() - 600, true)] {
            testing::reset();
            stored(due);
            handle(&mut Reminders::default(), &Context::default(), "r:i1");
            let calls = testing::calls();
            let names: Vec<_> = calls.iter().map(|c| c.name).collect();
            assert_eq!(names, ["storage.get", "messages.send", "storage.delete"]);
            assert_eq!(calls[1].args[0], "\"c1\"");
            assert!(calls[1].args[1].contains("you asked me to remind you"));
            assert!(calls[1].args[1].contains("tea"));
            assert!(calls[1].args[1].contains("m1"));
            assert_eq!(calls[1].args[1].contains("late: I was offline"), late);
            assert_eq!(calls[2].args[0], "\"r:i1\"");
        }
    }

    /// A timer whose reminder is gone (cancelled) sends nothing.
    #[test]
    fn a_cancelled_reminder_sends_nothing() {
        testing::reset();
        handle(&mut Reminders::default(), &Context::default(), "r:gone");
        assert_eq!(testing::call_names(), ["storage.get"]);
    }
}
