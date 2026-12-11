//! How long a giveaway runs, as people type it (`30m`, `1h 30m`, `2 days`), and how to say a
//! duration back.
//!
//! Not `zaun_bot::duration`: its `TooLong` doesn't tell "that number is too large" from "the
//! longest giveaway is 30 days", and its `describe` doesn't keep to two adjacent units, so the
//! sentences members see would change.

/// The shortest giveaway, in seconds.
pub const MIN_SECS: u64 = 10;
/// The longest giveaway: 30 days.
pub const MAX_SECS: u64 = 30 * 86_400;

/// Parses a duration: numbers with units (`s`, `m`, `h`, `d`, `w`, or words like `minutes`),
/// in any order and with or without spaces, like `90s`, `1h30m` or `2 days 3 hours`.
///
/// # Errors
/// A sentence for the person who typed it.
pub fn parse(text: &str) -> Result<u64, String> {
    let s = text.trim().to_lowercase();
    if s.is_empty() {
        return Err("say how long it runs, like 30m, 2h or 1d".to_owned());
    }
    let mut total: u64 = 0;
    let mut chars = s.chars().peekable();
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
                "\"{}\" doesn't start with a number; try 30m, 2h or 1d",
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
            .ok_or_else(|| "the longest giveaway is 30 days".to_owned())?;
    }
    if total < MIN_SECS {
        return Err(format!("the shortest giveaway is {MIN_SECS} seconds"));
    }
    if total > MAX_SECS {
        return Err("the longest giveaway is 30 days".to_owned());
    }
    Ok(total)
}

/// Says a duration in at most two adjacent units: `2 hours 5 minutes`, `30 seconds`.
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
        "a moment".to_owned()
    } else {
        parts.join(" ")
    }
}

/// When something is due, from now: `in 2 hours 5 minutes`, or `any moment now` once it is.
pub fn until(secs: u64) -> String {
    if secs == 0 {
        "any moment now".to_owned()
    } else {
        format!("in {}", say(secs))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn parses_short_and_long_forms() {
        assert_eq!(parse("30m").unwrap(), 1800);
        assert_eq!(parse("1h").unwrap(), 3600);
        assert_eq!(parse("2d").unwrap(), 2 * 86_400);
        assert_eq!(parse("1h30m").unwrap(), 5400);
        assert_eq!(parse("2 days, 3 hours").unwrap(), 2 * 86_400 + 3 * 3600);
        assert_eq!(parse(" 90 SECONDS ").unwrap(), 90);
        assert_eq!(parse("1w").unwrap(), 604_800);
        assert_eq!(parse("10s").unwrap(), 10);
        assert_eq!(parse("30d").unwrap(), MAX_SECS);
    }

    #[test]
    fn refuses_with_a_reason() {
        for bad in [
            "",
            "   ",
            "soon",
            "10",
            "5s",
            "31d",
            "5w",
            "3 fortnights",
            "1h x",
            "99999999999999999999h",
            "9999999999999999999w",
        ] {
            assert!(parse(bad).is_err(), "{bad:?} should be refused");
        }
        assert_eq!(parse("31d").unwrap_err(), "the longest giveaway is 30 days");
        assert_eq!(
            parse("5s").unwrap_err(),
            "the shortest giveaway is 10 seconds"
        );
    }

    #[test]
    fn says_durations_in_two_adjacent_units() {
        assert_eq!(say(30), "30 seconds");
        assert_eq!(say(3600 + 300), "1 hour 5 minutes");
        assert_eq!(say(86_400 + 5), "1 day");
        assert_eq!(say(2 * 604_800 + 86_400), "2 weeks 1 day");
        assert_eq!(until(0), "any moment now");
        assert_eq!(until(60), "in 1 minute");
    }
}
