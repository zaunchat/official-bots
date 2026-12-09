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
         {milestones}\
         Streaks broken: {}\n\n\
         One number at a time, one more than the last; you can count alone. A wrong number \
         starts the count again from 1. Only correct numbers stay in the channel.",
        g.channel_label(),
        g.count,
        g.next(),
        g.best,
        g.breaks,
    )
}

/// A wrong number broke the streak at `at` (the number itself is deleted).
pub fn broken(who: &str, at: u64, expected: u64, said: u64) -> String {
    let who = mention::member(who);
    if at == 0 {
        return format!("{who}, the count starts at **1**, not {said}.");
    }
    format!(
        "{who} broke the streak at **{at}**: the next number was **{expected}**, not {said}. \
         Start again from **1**."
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
    fn break_messages_name_the_number() {
        let wrong = broken("A", 24, 25, 27);
        assert!(wrong.contains("broke the streak at **24**"));
        assert!(wrong.contains("was **25**, not 27"));
        assert!(wrong.ends_with("Start again from **1**."));
        assert!(broken("A", 0, 1, 9).contains("starts at **1**, not 9"));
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
