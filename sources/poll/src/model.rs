//! A poll: its question, options and votes, and how a vote changes it. No host calls here.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The most options a poll may have (two rows of five buttons).
pub const MAX_OPTIONS: usize = 10;
/// The longest option label, in characters.
pub const MAX_OPTION_CHARS: usize = 55;

/// A poll as stored under `poll:<id>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Poll {
    /// The question.
    pub question: String,
    /// The options, in the order shown.
    pub options: Vec<String>,
    /// Who started it (member id), the only one who may close it.
    pub author: String,
    /// The author's name when the poll started, for the footer.
    pub author_name: String,
    /// Member id -> the option it voted for.
    pub votes: BTreeMap<String, usize>,
}

/// What a click on an option did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vote {
    /// A new vote.
    Cast,
    /// The member moved its vote to this option.
    Changed,
    /// The member clicked its own option again: the vote is taken back.
    Withdrawn,
}

/// Reads the options as typed: `a | b | c`, `a; b` or `a, b, c`. Empty means Yes / No.
///
/// # Errors
/// A sentence for the person who typed them.
pub fn parse_options(text: &str) -> Result<Vec<String>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(vec!["Yes".to_owned(), "No".to_owned()]);
    }
    let sep: &[char] = if text.contains(['|', ';']) {
        &['|', ';']
    } else {
        &[',']
    };
    let mut options: Vec<String> = Vec::new();
    for raw in text.split(sep).map(str::trim).filter(|s| !s.is_empty()) {
        if raw.chars().count() > MAX_OPTION_CHARS {
            return Err(format!(
                "each option can be at most {MAX_OPTION_CHARS} characters"
            ));
        }
        if options
            .iter()
            .any(|o| o.to_lowercase() == raw.to_lowercase())
        {
            return Err(format!("\"{raw}\" is in the list twice"));
        }
        options.push(raw.to_owned());
    }
    match options.len() {
        0 | 1 => Err("give at least two options, separated by commas".to_owned()),
        n if n > MAX_OPTIONS => Err(format!("a poll can have at most {MAX_OPTIONS} options")),
        _ => Ok(options),
    }
}

impl Poll {
    /// Records `member`'s click on option `index`.
    pub fn vote(&mut self, member: &str, index: usize) -> Option<Vote> {
        if index >= self.options.len() {
            return None;
        }
        Some(match self.votes.get(member).copied() {
            Some(old) if old == index => {
                self.votes.remove(member);
                Vote::Withdrawn
            }
            Some(_) => {
                self.votes.insert(member.to_owned(), index);
                Vote::Changed
            }
            None => {
                self.votes.insert(member.to_owned(), index);
                Vote::Cast
            }
        })
    }

    /// Votes per option, in option order.
    pub fn counts(&self) -> Vec<usize> {
        let mut counts = vec![0; self.options.len()];
        for &i in self.votes.values() {
            if let Some(c) = counts.get_mut(i) {
                *c += 1;
            }
        }
        counts
    }

    /// The result lines: each option with a bar, its votes and share. `closed` marks winners.
    pub fn lines(&self, closed: bool) -> String {
        let counts = self.counts();
        let total: usize = counts.iter().sum();
        let top = counts.iter().copied().max().unwrap_or(0);
        self.options
            .iter()
            .zip(&counts)
            .map(|(option, &n)| {
                let pct = (n * 100 + total / 2).checked_div(total).unwrap_or(0);
                let filled = (n * 10 + total / 2).checked_div(total).unwrap_or(0);
                let bar: String = "█".repeat(filled) + &"░".repeat(10 - filled);
                let win = if closed && n == top && n > 0 {
                    " 🏆"
                } else {
                    ""
                };
                let votes = if n == 1 {
                    "1 vote".to_owned()
                } else {
                    format!("{n} votes")
                };
                format!("**{option}**{win}\n`{bar}` {votes} · {pct}%")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The footer: total votes and who asked.
    pub fn footer(&self, closed: bool) -> String {
        let total = self.votes.len();
        let votes = if total == 1 {
            "1 vote".to_owned()
        } else {
            format!("{total} votes")
        };
        if closed {
            format!("Closed · {votes} · asked by {}", self.author_name)
        } else {
            format!(
                "{votes} · asked by {} · click your choice again to take it back",
                self.author_name
            )
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn poll(options: &[&str]) -> Poll {
        Poll {
            question: "Lunch?".to_owned(),
            options: options.iter().map(|s| (*s).to_owned()).collect(),
            author: "A".to_owned(),
            author_name: "Ada".to_owned(),
            votes: BTreeMap::new(),
        }
    }

    #[test]
    fn options_parse_from_commas_bars_or_nothing() {
        assert_eq!(parse_options("").unwrap(), ["Yes", "No"]);
        assert_eq!(
            parse_options("pizza, tacos ,soup").unwrap(),
            ["pizza", "tacos", "soup"]
        );
        assert_eq!(
            parse_options("salt, pepper | oil").unwrap(),
            ["salt, pepper", "oil"]
        );
        assert!(parse_options("one").is_err());
        assert!(parse_options("a, A").is_err());
        assert!(parse_options("1,2,3,4,5,6,7,8,9,10,11").is_err());
        assert!(parse_options(&format!("{}, b", "x".repeat(56))).is_err());
    }

    #[test]
    fn a_member_has_one_vote_that_moves_or_is_taken_back() {
        let mut p = poll(&["a", "b"]);
        assert_eq!(p.vote("m1", 0), Some(Vote::Cast));
        assert_eq!(p.vote("m2", 0), Some(Vote::Cast));
        assert_eq!(p.counts(), [2, 0]);
        assert_eq!(p.vote("m1", 1), Some(Vote::Changed));
        assert_eq!(p.counts(), [1, 1]);
        assert_eq!(p.vote("m1", 1), Some(Vote::Withdrawn));
        assert_eq!(p.counts(), [1, 0]);
        assert_eq!(p.vote("m1", 7), None);
    }

    #[test]
    fn lines_show_shares_and_winners_when_closed() {
        let mut p = poll(&["a", "b", "c"]);
        p.vote("m1", 0);
        p.vote("m2", 0);
        p.vote("m3", 1);
        let open = p.lines(false);
        assert!(open.contains("**a**\n`███████░░░` 2 votes · 67%"), "{open}");
        assert!(open.contains("**c**\n`░░░░░░░░░░` 0 votes · 0%"), "{open}");
        assert!(!open.contains('🏆'));
        assert!(p.lines(true).contains("**a** 🏆"));
        assert_eq!(p.footer(true), "Closed · 3 votes · asked by Ada");
        let empty = poll(&["a", "b"]);
        assert!(!empty.lines(true).contains('🏆'));
    }

    #[test]
    fn round_trips_through_json() {
        let mut p = poll(&["a", "b"]);
        p.vote("m1", 1);
        let back: Poll = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(back, p);
    }
}
