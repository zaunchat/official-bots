//! Durations as moderators type them (`10m`, `1h 30m`, `2 days`) and how to say them back.
//! The SDK's parser and words do the work; the bot keeps its own sentences, its bounds, and
//! says lengths to the minute.

use std::time::Duration;

use zaun_bot::duration::{self, DurationError};

/// The shortest timeout: one minute.
pub const MIN_SECS: u64 = 60;
/// The longest timeout the host allows: 28 days.
pub const MAX_SECS: u64 = 28 * 86_400;

/// Parses a duration: numbers with units (`s`, `m`, `h`, `d`, `w`, or words like `minutes`),
/// in any order and with or without spaces, like `90m`, `1h30m` or `2 days 3 hours`.
///
/// # Errors
/// A sentence for the moderator.
pub fn parse(text: &str) -> Result<u64, String> {
    let total = match duration::parse(text) {
        Ok(d) => d.as_secs(),
        // Only separators: nothing, which is shorter than a minute.
        Err(DurationError::Empty) if !text.trim().is_empty() => 0,
        Err(e) => return Err(why(text, &e)),
    };
    if total < MIN_SECS {
        return Err("the shortest is one minute".to_owned());
    }
    if total > MAX_SECS {
        return Err("the longest is 28 days".to_owned());
    }
    Ok(total)
}

/// The bot's sentence for what the SDK's parser refused.
fn why(text: &str, e: &DurationError) -> String {
    match e {
        DurationError::MissingUnit(n) => format!("{n} what? Add a unit, like {n}m or {n}h"),
        DurationError::UnknownUnit(u) => {
            format!("\"{u}\" is not a unit I know; use s, m, h, d or w")
        }
        DurationError::Invalid(t) => format!("\"{t}\" doesn't start with a number; try 10m or 2h"),
        DurationError::TooLong(_) if number_too_large(text) => {
            "that number is too large".to_owned()
        }
        DurationError::TooLong(_) => "that is too long".to_owned(),
        DurationError::Empty | DurationError::TooShort(_) => {
            "say how long, like 10m, 2h or 1d".to_owned()
        }
    }
}

/// Whether the parser stopped at a number too large to read, rather than at a total too long
/// to count: the first such number, with everything before it still counting.
fn number_too_large(text: &str) -> bool {
    let mut start = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_ascii_digit(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) if text[s..i].parse::<u64>().is_err() => {
                return !matches!(duration::parse(&text[..s]), Err(DurationError::TooLong(_)));
            }
            (false, Some(_)) => start = None,
            _ => {}
        }
    }
    false
}

/// Says a duration in words, to the minute: `1 hour 30 minutes`, `2 days`.
#[must_use]
pub fn say(secs: u64) -> String {
    if secs < 60 {
        return format!("{secs} seconds");
    }
    duration::describe(Duration::from_secs(secs - secs % 60), 2)
}

/// How long ago `then` was, at `now` (both ms), in rough words: `just now`, `5 minutes ago`,
/// `3 days ago`.
#[must_use]
pub fn ago(then: u64, now: u64) -> String {
    let secs = now.saturating_sub(then) / 1000;
    if secs < 60 {
        return "just now".to_owned();
    }
    let (n, unit) = match secs {
        s if s < 3600 => (s / 60, "minute"),
        s if s < 86_400 => (s / 3600, "hour"),
        s if s < 60 * 86_400 => (s / 86_400, "day"),
        s => (s / (30 * 86_400), "month"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn parses_what_moderators_type() {
        assert_eq!(parse("10m").unwrap(), 600);
        assert_eq!(parse("1h 30m").unwrap(), 5400);
        assert_eq!(parse("2 days").unwrap(), 172_800);
        assert_eq!(parse("1w").unwrap(), 604_800);
        assert_eq!(parse("28d").unwrap(), MAX_SECS);
    }

    #[test]
    fn refuses_what_the_host_would() {
        assert!(parse("").is_err());
        assert!(parse("30s").is_err());
        assert!(parse("29d").is_err());
        assert!(parse("soon").is_err());
        assert!(parse("10").is_err());
        assert!(parse("5 parsecs").is_err());
    }

    #[test]
    fn says_durations_and_ages() {
        assert_eq!(say(600), "10 minutes");
        assert_eq!(say(5400), "1 hour 30 minutes");
        assert_eq!(say(86_400), "1 day");
        assert_eq!(say(MAX_SECS), "4 weeks");
        assert_eq!(ago(0, 30_000), "just now");
        assert_eq!(ago(0, 3 * 3_600_000), "3 hours ago");
        assert_eq!(ago(0, 86_400_000), "1 day ago");
    }

    /// Every sentence the parser can answer, as moderators have read them.
    #[test]
    fn says_why_not() {
        let why = |t: &str| parse(t).unwrap_err();
        assert_eq!(why(" "), "say how long, like 10m, 2h or 1d");
        assert_eq!(why(" , "), "the shortest is one minute");
        assert_eq!(
            why("Soon"),
            "\"Soon\" doesn't start with a number; try 10m or 2h"
        );
        assert_eq!(
            why("10m x"),
            "\"10m x\" doesn't start with a number; try 10m or 2h"
        );
        assert_eq!(why("10"), "10 what? Add a unit, like 10m or 10h");
        assert_eq!(
            why("5 Parsecs"),
            "\"parsecs\" is not a unit I know; use s, m, h, d or w"
        );
        assert_eq!(why("99999999999999999999m"), "that number is too large");
        assert_eq!(why("1m 99999999999999999999m"), "that number is too large");
        assert_eq!(why("9999999999999999w"), "that is too long");
        assert_eq!(
            why("9999999999999999w 99999999999999999999m"),
            "that is too long"
        );
        assert_eq!(why("30s"), "the shortest is one minute");
        assert_eq!(why("29d"), "the longest is 28 days");
        assert_eq!(parse(" 1H, 30 mins ").unwrap(), 5400);
        assert_eq!(parse("90s").unwrap(), 90);
    }

    #[test]
    fn says_every_length() {
        assert_eq!(say(0), "0 seconds");
        assert_eq!(say(1), "1 seconds");
        assert_eq!(say(59), "59 seconds");
        assert_eq!(say(60), "1 minute");
        assert_eq!(say(90), "1 minute");
        assert_eq!(say(3601), "1 hour");
        assert_eq!(say(3661), "1 hour 1 minute");
        assert_eq!(say(694_861), "1 week 1 day");
        assert_eq!(ago(0, 59 * 86_400_000), "59 days ago");
        assert_eq!(ago(0, 400 * 86_400_000), "13 months ago");
    }
}
