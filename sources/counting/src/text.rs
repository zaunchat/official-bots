//! The bot's longer messages, kept apart from the logic so they read as a whole.

use zaun_bot::mention;

use crate::game::Game;

/// `/counting status`.
pub fn status(g: &Game) -> String {
    if g.channel.is_none() {
        return format!(
            "Counting is off. A moderator turns it on with `/counting-admin set-channel`.\n\
             The best so far is **{}**.",
            g.best
        );
    }
    let last = g
        .last_member
        .as_deref()
        .map_or("nobody yet".to_owned(), mention::member);
    let milestones = if g.milestones.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = g
            .milestones
            .iter()
            .rev()
            .take(5)
            .map(|m| format!("**{}** by {}", m.count, mention::member(&m.member)))
            .collect();
        format!("Milestones: {}\n", list.join(", "))
    };
    format!(
        "**Counting** in {}\n\
         Current count: **{}** (the next number is **{}**)\n\
         Best: **{}**\n\
         Last counted by: {last}\n\
         {milestones}\n\
         One number at a time, one more than the last; you can count alone. Only correct \
         numbers stay in the channel: anything else is deleted, and the count goes on.",
        g.channel_label(),
        g.count,
        g.next(),
        g.best,
    )
}

/// A wrong number (deleted): what comes next. The count does not change.
pub fn wrong(who: &str, expected: u64) -> String {
    format!(
        "{}, the next number is **{expected}**.",
        mention::member(who)
    )
}

/// The message holding the count was edited or deleted (`verb`); the count stands.
pub fn count_message_gone(g: &Game, verb: &str) -> String {
    let who = g
        .last_member
        .as_deref()
        .map_or("Someone".to_owned(), mention::member);
    format!(
        "{who} {verb} their number **{count}**. The count is still **{count}**: the next number \
         is **{next}**.",
        count = g.count,
        next = g.next(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_number_hears_what_comes_next() {
        assert_eq!(wrong("A", 25), "<@A>, the next number is **25**.");
    }

    #[test]
    fn status_reads_well_off_and_on() {
        let mut g = Game::default();
        assert!(status(&g).contains("Counting is off"));
        g.channel = Some("C".into());
        g.channel_name = Some("counting".into());
        g.play("a", "m", Some(1), 0);
        let s = status(&g);
        assert!(s.contains("#counting"));
        assert!(s.contains("the next number is **2**"));
        assert!(s.contains("Last counted by: <@a>"));
        assert!(s.contains("you can count alone"));
        assert!(s.contains("the count goes on"));
        assert!(!s.contains("Milestones"));
        g.set_count(999);
        g.play("b", "m2", Some(1000), 1);
        assert!(status(&g).contains("Milestones: **1000** by <@b>\n"));
    }

    #[test]
    fn a_lost_count_says_who_and_what_comes_next() {
        let mut g = Game::default();
        g.play("a", "m", Some(1), 0);
        let s = count_message_gone(&g, "deleted");
        assert!(s.starts_with("<@a> deleted their number **1**"));
        assert!(s.contains("the next number is **2**"));
    }
}
