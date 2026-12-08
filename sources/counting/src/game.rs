//! The counting game: what a posted number does to the count, and how a message is read as a
//! number. No host calls here.

use serde::{Deserialize, Serialize};

/// How long after a correct number another member's copy of it is forgiven, in ms: two people
/// who typed the same number at once should not break the streak.
pub const GRACE_MS: u64 = 2_000;
/// Every multiple of this is a milestone.
pub const MILESTONE: u64 = 1_000;
/// How many milestones are remembered.
pub const MILESTONES_KEPT: usize = 10;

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
    /// How many times the streak was broken.
    #[serde(default)]
    pub breaks: u64,
    /// The latest milestones, oldest first (at most [`MILESTONES_KEPT`]).
    #[serde(default)]
    pub milestones: Vec<Milestone>,
}

/// Why a streak broke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// The number was not the next one.
    Wrong {
        /// What they wrote.
        said: u64,
    },
    /// The same member counted twice in a row.
    Twice,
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
    /// Another member's copy of the number just counted, within [`GRACE_MS`]: forgiven, and
    /// deleted as a duplicate.
    Late,
    /// The streak broke at `at` (the count before), and starts again from 1.
    Broken {
        /// The count when it broke.
        at: u64,
        /// The next number that was expected.
        expected: u64,
        /// Why.
        why: Why,
    },
}

impl Game {
    /// The number that comes next.
    #[must_use]
    pub fn next(&self) -> u64 {
        self.count.saturating_add(1)
    }

    /// Plays message `message_id` by `author` at `at` (ms), whose text read as `number`
    /// (`None`: not a number). Updates the game and says what happened.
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
        let same_member = self.last_member.as_deref() == Some(author);
        if said == self.count
            && self.count > 0
            && !same_member
            && at.saturating_sub(self.last_at) <= GRACE_MS
        {
            return Outcome::Late;
        }
        if same_member {
            return self.fail(expected, Why::Twice);
        }
        if said != expected {
            return self.fail(expected, Why::Wrong { said });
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

    fn fail(&mut self, expected: u64, why: Why) -> Outcome {
        let at = self.count;
        if at > 0 {
            self.breaks += 1;
        }
        self.restart();
        Outcome::Broken { at, expected, why }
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
    fn a_wrong_number_breaks_the_streak() {
        let mut g = game();
        g.play("a", "m1", Some(1), 0);
        g.play("b", "m2", Some(2), 10_000);
        let out = g.play("a", "m3", Some(4), 20_000);
        assert_eq!(
            out,
            Outcome::Broken {
                at: 2,
                expected: 3,
                why: Why::Wrong { said: 4 }
            }
        );
        assert_eq!(g.count, 0);
        assert_eq!(g.best, 2);
        assert_eq!(g.breaks, 1);
        assert_eq!(g.last_member, None);
        // And it starts again from 1, whoever broke it.
        assert!(matches!(
            g.play("a", "m4", Some(1), 30_000),
            Outcome::Counted { count: 1, .. }
        ));
    }

    #[test]
    fn the_same_member_twice_in_a_row_breaks_it_even_with_the_right_number() {
        let mut g = game();
        g.play("a", "m1", Some(1), 0);
        let out = g.play("a", "m2", Some(2), 10_000);
        assert_eq!(
            out,
            Outcome::Broken {
                at: 1,
                expected: 2,
                why: Why::Twice
            }
        );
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
            Outcome::Broken {
                why: Why::Wrong { said: 2 },
                ..
            }
        ));
    }

    #[test]
    fn the_same_member_repeating_their_number_is_not_forgiven() {
        let mut g = game();
        g.play("a", "m1", Some(1), 0);
        assert!(matches!(
            g.play("a", "m2", Some(1), 500),
            Outcome::Broken {
                why: Why::Twice,
                ..
            }
        ));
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
    fn a_wrong_first_number_is_not_counted_as_a_break() {
        let mut g = game();
        let out = g.play("a", "m1", Some(5), 0);
        assert!(matches!(
            out,
            Outcome::Broken {
                at: 0,
                expected: 1,
                ..
            }
        ));
        assert_eq!(g.breaks, 0);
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
        assert_eq!(minimal.breaks, 0);
    }
}
