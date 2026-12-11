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

pub fn handle(bot: &Welcome, ctx: &Context, member: &Member) {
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

    fn member(bot_id: Option<&str>, joined_at: u64) -> Member {
        Member {
            member_id: "NEW".to_owned(),
            display_name: "Ada".to_owned(),
            role_ids: vec![],
            joined_at,
            bot_id: bot_id.map(str::to_owned),
            voice_channel: None,
            status_text: None,
            status_emoji: None,
        }
    }

    fn welcoming() -> Welcome {
        Welcome {
            settings: settings::Settings {
                channel: Some("WELCOME".to_owned()),
                channel_name: None,
                message: Some("Hi {member}".to_owned()),
                dm: Some("Hello {name}".to_owned()),
            },
        }
    }

    /// A new member gets the channel welcome (mentioning them) and the direct message.
    #[test]
    fn a_new_member_is_welcomed_in_the_channel_and_by_dm() {
        zaun_bot::testing::reset();
        let dm: core::result::Result<(String, String), HostError> =
            Ok(("DM".to_owned(), "M2".to_owned()));
        zaun_bot::testing::answer("messages.dm", dm);
        handle(&welcoming(), &Context::default(), &member(None, now_ms()));
        let calls = zaun_bot::testing::calls();
        let names: Vec<_> = calls.iter().map(|c| c.name).collect();
        assert_eq!(names, ["messages.send", "messages.dm"]);
        assert_eq!(calls[0].args[0], "\"WELCOME\"");
        assert!(calls[0].args[1].contains("Hi <@NEW>"));
        assert!(
            calls[0].args[1].contains("\"NEW\""),
            "the welcome notifies them"
        );
        assert_eq!(calls[1].args[0], "\"NEW\"");
        assert!(calls[1].args[1].contains("Hello Ada"));
    }

    /// Bots are not welcomed (an old join only logs, which needs a host: see `fresh`).
    #[test]
    fn bots_are_left_alone() {
        zaun_bot::testing::reset();
        handle(
            &welcoming(),
            &Context::default(),
            &member(Some("B"), now_ms()),
        );
        assert!(zaun_bot::testing::calls().is_empty());
    }
}
