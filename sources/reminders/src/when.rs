//! Durations as people type them (`10m`, `1h 30m`, `2 days`) and how to say them back.

use zaun_bot::duration::{self, DurationError};

/// The shortest reminder, in seconds.
pub const MIN_SECS: u64 = 10;
/// The longest reminder: 365 days.
pub const MAX_SECS: u64 = 365 * 24 * 3600;

/// Parses a duration with the SDK's parser ([`duration::parse`]): numbers with units (`s`,
/// `m`, `h`, `d`, `w`, or words like `minutes`), in any order and with or without spaces,
/// like `90s`, `1h30m` or `2 days 3 hours`.
///
/// # Errors
/// A sentence for the person who typed it (the bot's own, not the SDK's).
pub fn parse(text: &str) -> Result<u64, String> {
    let secs = duration::parse(text)
        .map_err(|e| match e {
            DurationError::Empty => "say when, like 10m, 2h or 1d".to_owned(),
            DurationError::Invalid(t) => {
                format!("\"{t}\" doesn't start with a number; try 10m or 2h")
            }
            DurationError::MissingUnit(n) => format!("{n} what? Add a unit, like {n}m or {n}h"),
            DurationError::UnknownUnit(u) => {
                format!("\"{u}\" is not a unit I know; use s, m, h, d or w")
            }
            DurationError::TooLong(_) | DurationError::TooShort(_) => too_long(text).to_owned(),
        })?
        .as_secs();
    if secs < MIN_SECS {
        return Err(format!("the shortest reminder is {MIN_SECS} seconds"));
    }
    if secs > MAX_SECS {
        return Err("the longest reminder is 365 days".to_owned());
    }
    Ok(secs)
}

/// Why `text` is too long to count, which the SDK's parser doesn't tell apart: the first
/// number it reached does not fit in 64 bits, or the total grew past that before it.
fn too_long(text: &str) -> &'static str {
    let lower = text.trim().to_lowercase();
    let mut start = None;
    for (i, c) in lower.char_indices().chain([(lower.len(), ' ')]) {
        match (c.is_ascii_digit(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if lower[s..i].parse::<u64>().is_err() {
                    // The total of the terms before this number already overflowed.
                    let before = duration::parse(&lower[..s]);
                    return if matches!(before, Err(DurationError::TooLong(_))) {
                        "that is too far away"
                    } else {
                        "that number is too large"
                    };
                }
                start = None;
            }
            _ => {}
        }
    }
    "that is too far away"
}

/// Says a duration in at most two units: `in 2 hours 5 minutes`, `in 30 seconds`.
pub fn say(secs: u64) -> String {
    let units = [
        (604_800, "week"),
        (86_400, "day"),
        (3600, "hour"),
        (60, "minute"),
        (1, "second"),
    ];
    let mut parts = Vec::new();
    let mut rest = secs;
    for (size, name) in units {
        if parts.len() == 2 {
            break;
        }
        let n = rest / size;
        if n > 0 {
            parts.push(format!("{n} {name}{}", if n == 1 { "" } else { "s" }));
            rest -= n * size;
        } else if !parts.is_empty() {
            // Two adjacent units only: "1 day 3 hours", never "1 day 5 seconds".
            break;
        }
    }
    if parts.is_empty() {
        "now".to_owned()
    } else {
        format!("in {}", parts.join(" "))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn parses_short_and_long_forms() {
        assert_eq!(parse("10m").unwrap(), 600);
        assert_eq!(parse("1h30m").unwrap(), 5400);
        assert_eq!(parse("2 days, 3 hours").unwrap(), 2 * 86_400 + 3 * 3600);
        assert_eq!(parse(" 90 SECONDS ").unwrap(), 90);
        assert_eq!(parse("1w").unwrap(), 604_800);
    }

    #[test]
    fn refuses_with_a_reason() {
        for bad in [
            "",
            "soon",
            "10",
            "5s",
            "400d",
            "3 fortnights",
            "99999999999999999999h",
        ] {
            assert!(parse(bad).is_err(), "{bad} should be refused");
        }
    }

    #[test]
    fn says_durations_in_two_adjacent_units() {
        assert_eq!(say(30), "in 30 seconds");
        assert_eq!(say(3600 + 300), "in 1 hour 5 minutes");
        assert_eq!(say(86_400 + 5), "in 1 day");
        assert_eq!(say(2 * 604_800 + 86_400), "in 2 weeks 1 day");
        assert_eq!(say(0), "now");
    }

    #[test]
    fn refusals_say_what_is_wrong() {
        for (text, why) in [
            ("", "say when, like 10m, 2h or 1d"),
            (" , ", "say when, like 10m, 2h or 1d"),
            (
                "Soon",
                "\"Soon\" doesn't start with a number; try 10m or 2h",
            ),
            (
                "10m!",
                "\"10m!\" doesn't start with a number; try 10m or 2h",
            ),
            ("10", "10 what? Add a unit, like 10m or 10h"),
            ("1h 30", "30 what? Add a unit, like 30m or 30h"),
            (
                "3 Fortnights",
                "\"fortnights\" is not a unit I know; use s, m, h, d or w",
            ),
            ("5s", "the shortest reminder is 10 seconds"),
            ("400d", "the longest reminder is 365 days"),
            ("99999999999999999999h", "that number is too large"),
            ("99999999999999999999", "that number is too large"),
            ("9999999999999999999h", "that is too far away"),
            ("1w 18446744073709551615s", "that is too far away"),
            (
                "9999999999999999999h 99999999999999999999s",
                "that is too far away",
            ),
            ("1h 99999999999999999999s", "that number is too large"),
        ] {
            assert_eq!(parse(text).unwrap_err(), why, "{text:?}");
        }
    }

    /// The parser this bot had before it used the SDK's, kept to check the port against.
    fn old_parse(text: &str) -> Result<u64, String> {
        let s = text.trim().to_lowercase();
        if s.is_empty() {
            return Err("say when, like 10m, 2h or 1d".to_owned());
        }
        let mut total: u64 = 0;
        let mut chars = s.chars().peekable();
        let mut any = false;
        while chars.peek().is_some() {
            while chars.peek().is_some_and(|c| c.is_whitespace() || *c == ',') {
                chars.next();
            }
            if chars.peek().is_none() {
                break;
            }
            let mut digits = String::new();
            while chars.peek().is_some_and(char::is_ascii_digit) {
                digits.extend(chars.next());
            }
            if digits.is_empty() {
                return Err(format!(
                    "\"{}\" doesn't start with a number; try 10m or 2h",
                    text.trim()
                ));
            }
            while chars.peek().is_some_and(|c| c.is_whitespace()) {
                chars.next();
            }
            let mut unit = String::new();
            while chars.peek().is_some_and(|c| c.is_alphabetic()) {
                unit.extend(chars.next());
            }
            let n: u64 = digits
                .parse()
                .map_err(|_| "that number is too large".to_owned())?;
            let per = match unit.as_str() {
                "s" | "sec" | "secs" | "second" | "seconds" => 1,
                "m" | "min" | "mins" | "minute" | "minutes" => 60,
                "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
                "d" | "day" | "days" => 86_400,
                "w" | "wk" | "wks" | "week" | "weeks" => 604_800,
                "" => return Err(format!("{n} what? Add a unit, like {n}m or {n}h")),
                other => {
                    return Err(format!(
                        "\"{other}\" is not a unit I know; use s, m, h, d or w"
                    ));
                }
            };
            total = n
                .checked_mul(per)
                .and_then(|x| total.checked_add(x))
                .ok_or_else(|| "that is too far away".to_owned())?;
            any = true;
        }
        if !any {
            return Err("say when, like 10m, 2h or 1d".to_owned());
        }
        if total < MIN_SECS {
            return Err(format!("the shortest reminder is {MIN_SECS} seconds"));
        }
        if total > MAX_SECS {
            return Err("the longest reminder is 365 days".to_owned());
        }
        Ok(total)
    }

    #[test]
    fn answers_as_the_old_parser_did() {
        let pieces = [
            "1",
            "10",
            "90",
            "0",
            "5",
            "18446744073709551615",
            "18446744073709551616",
            "9999999999999999999",
            "99999999999999999999",
            "s",
            "m",
            "h",
            "d",
            "w",
            "min",
            "Hours",
            "days",
            "wk",
            "y",
            "fortnight",
            "x",
            " ",
            "  ",
            ",",
            ", ",
            "!",
            "-",
            "é",
            "İ",
            "٣",
        ];
        let mut rng = zaun_bot::Rng::seeded(7);
        for _ in 0..50_000 {
            let n = rng.range(0, 6);
            let text: String = (0..n).filter_map(|_| rng.pick(&pieces).copied()).collect();
            assert_eq!(parse(&text), old_parse(&text), "{text:?}");
        }
    }
}
