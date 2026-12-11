//! The kinds of challenge, which one a member gets, the picture-pick challenge, and how tries
//! and cooldowns count. No host calls; tested natively.

use serde::{Deserialize, Serialize};
use zaun_bot::Rng;

/// What a member must do to be verified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Press **Verify**.
    #[default]
    Button,
    /// Type the code in a picture.
    Captcha,
    /// Press the button with the thing named.
    Emoji,
    /// Answer the community's question.
    Question,
}

impl Kind {
    /// From the command's choice value.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "button" => Some(Self::Button),
            "captcha" => Some(Self::Captcha),
            "emoji" => Some(Self::Emoji),
            "question" => Some(Self::Question),
            _ => None,
        }
    }

    /// In words, for the staff.
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Button => "a button press",
            Self::Captcha => "a code in a picture",
            Self::Emoji => "picking the named picture",
            Self::Question => "answering your question",
        }
    }
}

/// The challenge a member gets from **Verify** (`accessible` false) or from **Another kind of
/// challenge** (`accessible` true). Under a raid the main path is always the picture code; the
/// other path never gives a picture, so a member who cannot see one is never shut out.
#[must_use]
pub const fn pick(configured: Kind, has_question: bool, raid: bool, accessible: bool) -> Kind {
    if accessible {
        return if has_question {
            Kind::Question
        } else {
            Kind::Emoji
        };
    }
    if raid {
        return Kind::Captcha;
    }
    match configured {
        Kind::Question if !has_question => Kind::Emoji,
        k => k,
    }
}

/// The things the picture-pick challenge names: an emoji and its word.
pub const THINGS: &[(&str, &str)] = &[
    ("🍎", "Apple"),
    ("🐶", "Dog"),
    ("🚗", "Car"),
    ("🌙", "Moon"),
    ("⭐", "Star"),
    ("🎈", "Balloon"),
    ("🐟", "Fish"),
    ("🌳", "Tree"),
    ("🔑", "Key"),
    ("🎸", "Guitar"),
    ("☂️", "Umbrella"),
    ("🍌", "Banana"),
    ("🐱", "Cat"),
    ("🚲", "Bicycle"),
    ("🏠", "House"),
];

/// How many things the pick shows: twice as many under a raid.
#[must_use]
pub const fn things_shown(raid: bool) -> usize {
    if raid { 10 } else { 5 }
}

/// A picture pick: the things shown, in order, and the one to press.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub shown: Vec<(&'static str, &'static str)>,
    pub answer: &'static str,
}

/// A new pick of `n` things.
#[must_use]
pub fn new_pick(rng: &mut Rng, n: usize) -> Pick {
    let shown = rng.sample(THINGS, n.clamp(2, THINGS.len()));
    let answer = rng.pick(&shown).map_or("Apple", |t| t.1);
    Pick { shown, answer }
}

/// What a member typed as an answer to the question, as it is compared: lowercase, words
/// separated by single spaces, without punctuation at the ends.
#[must_use]
pub fn normalize_answer(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| c.is_ascii_punctuation())
        .to_lowercase()
}

/// Whether `typed` is one of `accepted`.
#[must_use]
pub fn answer_accepted(accepted: &[String], typed: &str) -> bool {
    let typed = normalize_answer(typed);
    !typed.is_empty() && accepted.iter().any(|a| normalize_answer(a) == typed)
}

/// The accepted answers from the staff's comma-separated list (at most 10, none empty).
#[must_use]
pub fn parse_answers(text: &str) -> Vec<String> {
    text.split(',')
        .map(normalize_answer)
        .filter(|a| !a.is_empty())
        .take(10)
        .collect()
}

/// A member's failed tries, and their cooldown once they ran out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tries {
    /// Failed tries since the last cooldown.
    pub failed: u32,
    /// No new challenge before this (Unix ms); 0 for none.
    pub cooldown_until: u64,
    /// When this record is forgotten (Unix ms).
    pub expires_at: u64,
}

/// What a failed try leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failed {
    /// This many tries are left.
    Left(u32),
    /// No tries left: no new challenge before this (Unix ms).
    CooledDown(u64),
}

/// How long a tries record outlives its last change.
pub const TRIES_KEPT_MS: u64 = 60 * 60 * 1000;

impl Tries {
    /// How long until a new challenge may start (ms), if the member is cooling down.
    #[must_use]
    pub const fn wait(&self, now: u64) -> Option<u64> {
        if self.cooldown_until > now {
            Some(self.cooldown_until - now)
        } else {
            None
        }
    }

    /// Counts a failed try with `limit` tries allowed and a `cooldown_ms` once they run out.
    pub fn fail(&mut self, limit: u32, cooldown_ms: u64, now: u64) -> Failed {
        if self.cooldown_until <= now && self.cooldown_until != 0 {
            // The last cooldown is over: a fresh set of tries.
            self.cooldown_until = 0;
        }
        self.failed += 1;
        let outcome = if self.failed >= limit.max(1) {
            self.failed = 0;
            self.cooldown_until = now + cooldown_ms;
            Failed::CooledDown(self.cooldown_until)
        } else {
            Failed::Left(limit.max(1) - self.failed)
        };
        self.expires_at = now.max(self.cooldown_until) + TRIES_KEPT_MS;
        outcome
    }
}

/// The tries allowed: at most two under a raid.
#[must_use]
pub fn tries_allowed(configured: u32, raid: bool) -> u32 {
    if raid {
        configured.clamp(1, 2)
    } else {
        configured.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_main_path_follows_the_setting_and_raids() {
        assert_eq!(pick(Kind::Button, false, false, false), Kind::Button);
        assert_eq!(pick(Kind::Emoji, false, false, false), Kind::Emoji);
        assert_eq!(pick(Kind::Captcha, true, false, false), Kind::Captcha);
        assert_eq!(pick(Kind::Question, true, false, false), Kind::Question);
        // A question kind without a question falls back to the pick.
        assert_eq!(pick(Kind::Question, false, false, false), Kind::Emoji);
        // Under a raid, the picture code.
        for k in [Kind::Button, Kind::Emoji, Kind::Question, Kind::Captcha] {
            assert_eq!(pick(k, true, true, false), Kind::Captcha);
        }
    }

    #[test]
    fn the_accessible_path_never_gives_a_picture() {
        for raid in [false, true] {
            for k in [Kind::Button, Kind::Emoji, Kind::Question, Kind::Captcha] {
                assert_eq!(pick(k, true, raid, true), Kind::Question);
                assert_eq!(pick(k, false, raid, true), Kind::Emoji);
            }
        }
    }

    #[test]
    fn picks_show_distinct_things_including_the_answer() {
        let mut rng = Rng::seeded(3);
        for raid in [false, true] {
            let p = new_pick(&mut rng, things_shown(raid));
            assert_eq!(p.shown.len(), if raid { 10 } else { 5 });
            assert!(p.shown.iter().any(|t| t.1 == p.answer));
            let mut words: Vec<_> = p.shown.iter().map(|t| t.1).collect();
            words.sort_unstable();
            words.dedup();
            assert_eq!(words.len(), p.shown.len());
        }
    }

    #[test]
    fn answers_compare_loosely() {
        let accepted = parse_answers(" Blue ,  the SKY,, ");
        assert_eq!(accepted, ["blue", "the sky"]);
        assert!(answer_accepted(&accepted, "BLUE"));
        assert!(answer_accepted(&accepted, "  the   sky. "));
        assert!(!answer_accepted(&accepted, "sky"));
        assert!(!answer_accepted(&accepted, "   "));
        assert!(!answer_accepted(&[], "blue"));
    }

    #[test]
    fn tries_run_out_into_a_cooldown_then_start_over() {
        let mut t = Tries::default();
        assert_eq!(t.wait(0), None);
        assert_eq!(t.fail(3, 600_000, 1_000), Failed::Left(2));
        assert_eq!(t.fail(3, 600_000, 2_000), Failed::Left(1));
        assert_eq!(t.fail(3, 600_000, 3_000), Failed::CooledDown(603_000));
        assert_eq!(t.wait(3_000), Some(600_000));
        assert_eq!(t.wait(603_000), None);
        assert_eq!(t.expires_at, 603_000 + TRIES_KEPT_MS);
        // After the cooldown, a full set again.
        assert_eq!(t.fail(3, 600_000, 700_000), Failed::Left(2));
        assert_eq!(t.cooldown_until, 0);
    }

    #[test]
    fn raids_allow_fewer_tries() {
        assert_eq!(tries_allowed(3, false), 3);
        assert_eq!(tries_allowed(3, true), 2);
        assert_eq!(tries_allowed(1, true), 1);
        assert_eq!(tries_allowed(0, false), 1);
        assert_eq!(Kind::parse("captcha"), Some(Kind::Captcha));
        assert_eq!(Kind::parse("nope"), None);
    }
}
