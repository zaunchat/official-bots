//! Durations as moderators type them (`10m`, `1h 30m`, `2 days`) and how to say them back.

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
    let s = text.trim().to_lowercase();
    if s.is_empty() {
        return Err("say how long, like 10m, 2h or 1d".to_owned());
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
            .and_then(|v| total.checked_add(v))
            .ok_or_else(|| "that is too long".to_owned())?;
    }
    if total < MIN_SECS {
        return Err("the shortest is one minute".to_owned());
    }
    if total > MAX_SECS {
        return Err("the longest is 28 days".to_owned());
    }
    Ok(total)
}

/// Says a duration in words, to the minute: `1 hour 30 minutes`, `2 days`.
#[must_use]
pub fn say(secs: u64) -> String {
    let units = [
        (604_800, "week"),
        (86_400, "day"),
        (3600, "hour"),
        (60, "minute"),
    ];
    let mut left = secs;
    let mut parts = Vec::new();
    for (size, name) in units {
        let n = left / size;
        if n > 0 {
            left -= n * size;
            parts.push(format!("{n} {name}{}", if n == 1 { "" } else { "s" }));
        }
    }
    if parts.is_empty() {
        return format!("{secs} seconds");
    }
    parts.truncate(2);
    parts.join(" ")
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
}
