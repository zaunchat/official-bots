//! `/verify status`: how verification is set up, and whether raid mode is on.

use zaun_bot::prelude::*;

use crate::{Verify, clock, verifying};

pub fn run(bot: &mut Verify, _: &Context, command: &CommandInteraction) -> Result {
    let s = bot.db.settings();
    let or_none = |v: Option<String>| v.unwrap_or_else(|| "none".to_owned());
    let mut lines = vec![
        format!(
            "**Role:** {}",
            or_none(s.role.as_deref().map(mention::role))
        ),
        format!(
            "**Panel:** {}",
            or_none(s.channel.as_deref().map(mention::channel))
        ),
        format!("**Challenge:** {}", s.challenge.describe()),
        format!(
            "**Question:** {}",
            if s.has_question() {
                format!(
                    "{} ({} accepted)",
                    s.question.clone().unwrap_or_default(),
                    s.answers.len()
                )
            } else {
                "none".to_owned()
            }
        ),
        format!(
            "**Limits:** {} tries, then {} minutes' wait; {} minutes to answer",
            s.attempts, s.cooldown_min, s.expires_min
        ),
        format!(
            "**Kick:** {}",
            s.kick_after_min
                .map_or_else(|| "off".to_owned(), |m| format!("after {m} minutes"))
        ),
        format!(
            "**Staff log:** {}",
            or_none(s.log.as_deref().map(mention::channel))
        ),
    ];
    lines.push(match s.raid {
        None => "**Raid detection:** off".to_owned(),
        Some(r) => format!(
            "**Raid detection:** {} joins within {} seconds, for {} minutes",
            r.joins,
            r.window_s,
            r.duration_s / 60
        ),
    });
    let raid = bot.db.raid();
    if raid.until > clock::now_ms() {
        lines.push(format!(
            "⚠️ **Raid mode is on** for {} more.",
            verifying::wait_words(raid.until - clock::now_ms())
        ));
    }
    super::tell(command, lines.join("\n"))
}
