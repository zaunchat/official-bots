//! The counting game: what a posted number does to the count, and how a message is read as a
//! number. No host calls here.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// How long after a correct number a copy of it is deleted without a notice, in ms: two people
/// who typed the same number at once, or one who sent it twice, are not told off.
pub const GRACE_MS: u64 = 2_000;
/// Every multiple of this is a milestone.
pub const MILESTONE: u64 = 1_000;
/// How many milestones are remembered.
pub const MILESTONES_KEPT: usize = 10;
/// A message older than this when it reaches the bot is never judged (ms): a late or repeated
/// delivery (a host restart, a backlog) leaves it as it is.
pub const STALE_MS: u64 = 60_000;

/// At most this many members' messages are deleted in a minute; past it they stay (a flood,
/// or a host handing over old messages, never empties the channel).
pub const DELETES_PER_MINUTE: usize = 20;

/// The deletions of the last minute ([`DELETES_PER_MINUTE`]). Kept in memory.
#[derive(Debug, Default)]
pub struct DeleteBudget {
    times: VecDeque<u64>,
}

impl DeleteBudget {
    /// Whether one more deletion may go at `now` (ms); counts it when it may.
    pub fn take(&mut self, now: u64) -> bool {
        while self
            .times
            .front()
            .is_some_and(|&t| now.saturating_sub(t) >= 60_000)
        {
            self.times.pop_front();
        }
        if self.times.len() >= DELETES_PER_MINUTE {
            return false;
        }
        self.times.push_back(now);
        true
    }
}

/// A multiple of [`MILESTONE`] the count reached.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Milestone {
    /// The number.
    pub count: u64,
    /// Who posted it.
    pub member: String,
    /// When (ms).
    pub at: u64,
}

/// The game, stored under `game`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    /// The counting channel; none means counting is off.
    pub channel: Option<String>,
    /// That channel's name when it was picked, for messages to moderators.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_name: Option<String>,
    /// The last correct number (0 before the first).
    pub count: u64,
    /// The highest count this community reached.
    pub best: u64,
    /// When `best` was reached (ms).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_at: Option<u64>,
    /// Who posted the last correct number.
    pub last_member: Option<String>,
    /// The message holding the last correct number.
    pub last_message: Option<String>,
    /// When that message was posted (ms).
    #[serde(default)]
    pub last_at: u64,
    /// The latest milestones, oldest first (at most [`MILESTONES_KEPT`]).
    #[serde(default)]
    pub milestones: Vec<Milestone>,
    /// The channel sequence of the newest message judged in the counting channel: nothing at
    /// or below it is judged again.
    #[serde(default)]
    pub judged_seq: u64,
}

/// Why a message in the counting channel is left alone, not judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    /// It holds the count.
    HoldsCount,
    /// Judged already, or older than one that was.
    Judged,
    /// Posted before the last counted number.
    BeforeCount,
    /// Older than [`STALE_MS`].
    Stale,
}

/// What a message in the counting channel does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Not a number: the message is deleted; the count does not change.
    NotANumber,
    /// The right number: the count is now `count`.
    Counted {
        /// The new count.
        count: u64,
        /// Whether it is a multiple of [`MILESTONE`].
        milestone: bool,
    },
    /// A copy of the number just counted, within [`GRACE_MS`]: forgiven, and deleted as a
    /// duplicate.
    Late,
    /// A wrong number: deleted; the count does not change.
    Wrong {
        /// The number that comes next.
        expected: u64,
        /// What they wrote.
        said: u64,
    },
}

impl Game {
    /// The number that comes next.
    #[must_use]
    pub fn next(&self) -> u64 {
        self.count.saturating_add(1)
    }

    /// Plays message `message_id` by `author` at `at` (ms), whose text read as `number`
    /// (`None`: not a number). Updates the game and says what happened. Anyone may post the
    /// next number, including whoever posted the last one: a member can count alone. Nothing a
    /// member posts resets the count; only a moderator does (`restart`, `set_count`).
    pub fn play(
        &mut self,
        author: &str,
        message_id: &str,
        number: Option<u64>,
        at: u64,
    ) -> Outcome {
        let Some(said) = number else {
            return Outcome::NotANumber;
        };
        let expected = self.next();
        if said == self.count && self.count > 0 && at.saturating_sub(self.last_at) <= GRACE_MS {
            return Outcome::Late;
        }
        if said != expected {
            return Outcome::Wrong { expected, said };
        }
        self.count = said;
        self.last_member = Some(author.to_owned());
        self.last_message = Some(message_id.to_owned());
        self.last_at = at;
        if said > self.best {
            self.best = said;
            self.best_at = Some(at);
        }
        let milestone = said % MILESTONE == 0;
        if milestone {
            self.milestones.push(Milestone {
                count: said,
                member: author.to_owned(),
                at,
            });
            let extra = self.milestones.len().saturating_sub(MILESTONES_KEPT);
            self.milestones.drain(..extra);
        }
        Outcome::Counted {
            count: said,
            milestone,
        }
    }

    /// Whether message `message_id` (channel sequence `sequence`, posted at `at` ms) is to be
    /// judged now (`now` ms): only a message newer than every one judged before, newer than the
    /// count, and fresh. A message the host hands over again, or late, is never deleted.
    pub fn check(&self, message_id: &str, sequence: u64, at: u64, now: u64) -> Result<(), Skip> {
        if self.holds_count(message_id) {
            return Err(Skip::HoldsCount);
        }
        // 0: a host that does not say (judged by the rest).
        if sequence != 0 && sequence <= self.judged_seq {
            return Err(Skip::Judged);
        }
        if at < self.last_at {
            return Err(Skip::BeforeCount);
        }
        if now.saturating_sub(at) > STALE_MS {
            return Err(Skip::Stale);
        }
        Ok(())
    }

    /// Notes that the message at channel sequence `sequence` was judged.
    pub fn judged(&mut self, sequence: u64) {
        self.judged_seq = self.judged_seq.max(sequence);
    }

    /// Counts in `channel` from now on: sequences are per channel, so the next one starts
    /// fresh.
    pub fn move_to(&mut self, channel: &str) {
        if self.channel.as_deref() != Some(channel) {
            self.judged_seq = 0;
        }
        self.channel = Some(channel.to_owned());
    }

    /// Starts again from 1 (the best stays).
    pub fn restart(&mut self) {
        self.count = 0;
        self.last_member = None;
        self.last_message = None;
        self.last_at = 0;
    }

    /// Sets the count by hand (a moderator repairing it): nobody counted it, so anyone may
    /// post the next number.
    pub fn set_count(&mut self, count: u64) {
        self.restart();
        self.count = count;
        if count > self.best {
            self.best = count;
        }
    }

    /// Whether `message_id` holds the current count (its edit or deletion matters).
    #[must_use]
    pub fn holds_count(&self, message_id: &str) -> bool {
        self.last_message.as_deref() == Some(message_id)
    }

    /// How to name the counting channel to members.
    #[must_use]
    pub fn channel_label(&self) -> String {
        match (&self.channel, &self.channel_name) {
            (None, _) => "not set".to_owned(),
            (Some(_), Some(name)) => format!("#{name}"),
            (Some(id), None) => format!("<#{id}>"),
        }
    }
}

/// A decimal digit's value: ASCII, Arabic-Indic (٠-٩) or Extended Arabic-Indic (۰-۹).
fn digit(c: char) -> Option<u64> {
    let v = match c {
        '0'..='9' => c as u32 - '0' as u32,
        '\u{0660}'..='\u{0669}' => c as u32 - 0x0660,
        '\u{06F0}'..='\u{06F9}' => c as u32 - 0x06F0,
        _ => return None,
    };
    Some(u64::from(v))
}

/// Reads a message as a number: the whole message (spaces around it aside) must be one whole
/// number, in digits, optionally grouped by commas in threes (`1,000`). `-3`, `1.5`, `12!`,
/// `12 nice` and `twelve` are not numbers.
#[must_use]
pub fn parse_number(text: &str) -> Option<u64> {
    let text = text.trim();
    let push = |value: u64, d: u64| value.checked_mul(10)?.checked_add(d);
    let mut groups = text.split(',');
    let first = groups.next()?;
    let grouped = text.contains(',');
    let mut value = 0;
    let mut digits = 0;
    for c in first.chars() {
        value = push(value, digit(c)?)?;
        digits += 1;
    }
    if digits == 0 || (grouped && digits > 3) {
        return None;
    }
    for group in groups {
        if group.chars().count() != 3 {
            return None;
        }
        for c in group.chars() {
            value = push(value, digit(c)?)?;
        }
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn game() -> Game {
        Game {
            channel: Some("C".into()),
            ..Game::default()
        }
    }

    #[test]
    fn reads_numbers() {
        for (text, n) in [
            ("1", 1),
            ("  42  ", 42),
            ("1,000", 1000),
            ("12,345,678", 12_345_678),
            ("٤٢", 42),
            ("۱۲۳", 123),
            ("007", 7),
            ("\n5\n", 5),
        ] {
            assert_eq!(parse_number(text), Some(n), "{text:?}");
        }
        for text in [
            "",
            " ",
            "hi",
            "-3",
            "+3",
            "1.5",
            "12abc",
            "12!",
            "7 lucky",
            "1 2",
            "1,00",
            "1,0000",
            "1234,567",
            ",123",
            "1,",
            "one",
            "x1",
            "١٢a",
            "99999999999999999999999",
        ] {
            assert_eq!(parse_number(text), None, "{text:?}");
        }
    }

    #[test]
    fn counts_up_and_keeps_the_best() {
        let mut g = game();
        assert_eq!(
            g.play("a", "m1", Some(1), 1_000),
            Outcome::Counted {
                count: 1,
                milestone: false
            }
        );
        assert_eq!(
            g.play("b", "m2", Some(2), 9_000),
            Outcome::Counted {
                count: 2,
                milestone: false
            }
        );
        assert_eq!(g.count, 2);
        assert_eq!(g.best, 2);
        assert_eq!(g.best_at, Some(9_000));
        assert!(g.holds_count("m2"));
        assert_eq!(g.next(), 3);
    }

    #[test]
    fn every_thousand_is_a_milestone_and_the_last_ten_are_kept() {
        let mut g = game();
        g.set_count(998);
        assert!(matches!(
            g.play("a", "m1", Some(999), 0),
            Outcome::Counted {
                milestone: false,
                ..
            }
        ));
        assert_eq!(
            g.play("b", "m2", Some(1000), 10_000),
            Outcome::Counted {
                count: 1000,
                milestone: true
            }
        );
        assert_eq!(
            g.milestones,
            [Milestone {
                count: 1000,
                member: "b".into(),
                at: 10_000
            }]
        );
        for k in 2..=12 {
            g.set_count(k * 1000 - 1);
            g.play("a", "m", Some(k * 1000), k);
        }
        assert_eq!(g.milestones.len(), MILESTONES_KEPT);
        assert_eq!(g.milestones.first().map(|m| m.count), Some(3000));
        assert_eq!(g.milestones.last().map(|m| m.count), Some(12_000));
    }

    #[test]
    fn a_wrong_number_changes_nothing() {
        let mut g = game();
        g.play("a", "m1", Some(1), 0);
        g.play("b", "m2", Some(2), 10_000);
        let before = g.clone();
        assert_eq!(
            g.play("c", "m3", Some(345_345), 20_000),
            Outcome::Wrong {
                expected: 3,
                said: 345_345
            }
        );
        assert_eq!(g, before);
        // The count goes on from where it was.
        assert!(matches!(
            g.play("a", "m4", Some(3), 30_000),
            Outcome::Counted { count: 3, .. }
        ));
    }

    #[test]
    fn one_member_can_count_alone() {
        let mut g = game();
        for n in 1..=5 {
            assert_eq!(
                g.play("a", &format!("m{n}"), Some(n), n * 10_000),
                Outcome::Counted {
                    count: n,
                    milestone: false
                }
            );
        }
        assert_eq!(g.count, 5);
        assert_eq!(g.last_member.as_deref(), Some("a"));
    }

    #[test]
    fn the_same_number_at_once_from_someone_else_is_forgiven() {
        let mut g = game();
        g.play("a", "m1", Some(1), 0);
        g.play("b", "m2", Some(2), 10_000);
        assert_eq!(g.play("c", "m3", Some(2), 11_500), Outcome::Late);
        assert_eq!(g.count, 2);
        // Too late: it is a wrong number.
        assert!(matches!(
            g.play("c", "m4", Some(2), 13_000),
            Outcome::Wrong { said: 2, .. }
        ));
        assert_eq!(g.count, 2);
    }

    #[test]
    fn a_number_sent_twice_by_its_author_is_forgiven() {
        let mut g = game();
        g.play("a", "m1", Some(1), 0);
        assert_eq!(g.play("a", "m2", Some(1), 500), Outcome::Late);
        assert_eq!(g.count, 1);
        assert!(g.holds_count("m1"));
    }

    #[test]
    fn text_changes_nothing() {
        let mut g = game();
        g.play("a", "m1", Some(1), 0);
        let before = g.clone();
        assert_eq!(g.play("b", "m2", None, 1), Outcome::NotANumber);
        // Not even for the member who counted last.
        assert_eq!(g.play("a", "m3", None, 2), Outcome::NotANumber);
        assert_eq!(g, before);
    }

    #[test]
    fn the_count_starts_at_one() {
        let mut g = game();
        assert_eq!(
            g.play("a", "m1", Some(5), 0),
            Outcome::Wrong {
                expected: 1,
                said: 5
            }
        );
        assert_eq!(g.count, 0);
    }

    #[test]
    fn moderators_can_set_the_count() {
        let mut g = game();
        g.play("a", "m1", Some(1), 0);
        g.set_count(50);
        assert_eq!(g.count, 50);
        assert_eq!(g.best, 50);
        assert_eq!(g.last_member, None);
        // Anyone may post 51, including whoever counted last before.
        assert!(matches!(
            g.play("a", "m2", Some(51), 10_000),
            Outcome::Counted { count: 51, .. }
        ));
    }

    #[test]
    fn round_trips_through_json_and_reads_older_records() {
        let mut g = game();
        g.channel_name = Some("counting".into());
        g.play("a", "m1", Some(1), 5);
        let back: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
        assert_eq!(back, g);
        assert_eq!(back.channel_label(), "#counting");
        let minimal: Game = serde_json::from_str(
            r#"{"channel":null,"count":3,"best":9,"last_member":null,"last_message":null}"#,
        )
        .unwrap();
        assert_eq!(minimal.count, 3);
        // 1.1.0 and older kept how often the streak broke; it is read and dropped.
        let older: Game = serde_json::from_str(
            r#"{"channel":"C","count":7,"best":9,"last_member":"a","last_message":"m","breaks":4}"#,
        )
        .unwrap();
        assert_eq!(older.count, 7);
    }

    /// What the message handler does with a message: `None` when it is left alone.
    fn deliver(g: &mut Game, id: &str, seq: u64, n: u64, at: u64, now: u64) -> Option<Outcome> {
        g.check(id, seq, at, now).ok()?;
        g.judged(seq);
        Some(g.play("a", id, Some(n), at))
    }

    /// The incident of 2026-12-10: a host restart handed the bot all 80 numbers of the channel
    /// again. None of them may be judged (each would have read as a wrong number and gone).
    #[test]
    fn a_replayed_channel_deletes_nothing() {
        let mut g = game();
        for n in 1..=80 {
            let at = n * 1_000;
            let out = deliver(&mut g, &format!("m{n}"), n, n, at, at + 50);
            assert!(matches!(out, Some(Outcome::Counted { .. })), "{n}");
        }
        let now = 80_000 + 500;
        for n in 1..=80 {
            assert_eq!(
                deliver(&mut g, &format!("m{n}"), n, n, n * 1_000, now),
                None,
                "{n}"
            );
        }
        // The same again, read back from storage by a new instance.
        let mut back: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
        for n in 1..=80 {
            assert_eq!(
                deliver(&mut back, &format!("m{n}"), n, n, n * 1_000, now),
                None
            );
        }
        assert_eq!(back.count, 80);
        // The game goes on.
        assert!(matches!(
            deliver(&mut back, "m81", 81, 81, 81_000, 81_010),
            Some(Outcome::Counted { count: 81, .. })
        ));
    }

    #[test]
    fn a_message_delivered_twice_is_judged_once() {
        let mut g = game();
        deliver(&mut g, "m1", 1, 1, 1_000, 1_000).unwrap();
        // The count's own message again: not a "late copy" of itself.
        assert_eq!(g.check("m1", 1, 1_000, 1_100), Err(Skip::HoldsCount));
        // A wrong number delivered twice is judged (deleted) once.
        assert!(matches!(
            deliver(&mut g, "m2", 2, 7, 2_000, 2_000),
            Some(Outcome::Wrong { .. })
        ));
        assert_eq!(g.check("m2", 2, 2_000, 2_100), Err(Skip::Judged));
    }

    #[test]
    fn an_older_message_after_a_newer_one_is_left_alone() {
        let mut g = game();
        deliver(&mut g, "m1", 1, 1, 1_000, 1_000).unwrap();
        deliver(&mut g, "m3", 3, 2, 3_000, 3_000).unwrap();
        // Sequence 2 arrives last (out of order): never judged, so never deleted.
        assert_eq!(g.check("m2", 2, 2_000, 3_100), Err(Skip::Judged));
        assert_eq!(g.count, 2);
    }

    #[test]
    fn a_late_or_pre_upgrade_message_is_left_alone() {
        let mut g = game();
        deliver(&mut g, "m1", 1, 1, 1_000, 1_000).unwrap();
        assert_eq!(g.check("m2", 2, 2_000, 2_001 + STALE_MS), Err(Skip::Stale));
        // A record from 1.2.0 knows no sequence, but the time of the count.
        let mut older: Game = serde_json::from_str(
            r#"{"channel":"C","count":80,"best":80,"last_member":"a","last_message":"m80","last_at":80000}"#,
        )
        .unwrap();
        assert_eq!(older.judged_seq, 0);
        assert_eq!(older.check("m5", 5, 5_000, 80_100), Err(Skip::BeforeCount));
        assert_eq!(deliver(&mut older, "m5", 5, 5, 5_000, 80_100), None);
        assert!(matches!(
            deliver(&mut older, "m81", 81, 81, 81_000, 81_000),
            Some(Outcome::Counted { count: 81, .. })
        ));
    }

    #[test]
    fn a_new_counting_channel_starts_its_sequence_again() {
        let mut g = game();
        deliver(&mut g, "m1", 9, 1, 1_000, 1_000).unwrap();
        g.move_to("C");
        assert_eq!(g.judged_seq, 9);
        g.move_to("D");
        assert_eq!(g.judged_seq, 0);
        assert_eq!(g.channel.as_deref(), Some("D"));
    }

    #[test]
    fn deletions_are_capped_per_minute() {
        let mut budget = DeleteBudget::default();
        for i in 0..DELETES_PER_MINUTE as u64 {
            assert!(budget.take(1_000 + i));
        }
        assert!(!budget.take(2_000));
        assert!(!budget.take(60_999));
        assert!(budget.take(61_000));
    }
}
