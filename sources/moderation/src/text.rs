//! The bot's longer messages, and how it cuts and quotes the text it shows.

use zaun_bot::prelude::*;

/// How much of a message's text an edit entry quotes.
pub const QUOTE_MAX: usize = 1500;

/// `text` cut to `max` characters, with an ellipsis when cut.
pub fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut s: String = text.chars().take(max.saturating_sub(1)).collect();
    s.push('…');
    s
}

/// `text` as a Markdown quote.
pub fn quote(text: &str) -> String {
    let text = cut(text, QUOTE_MAX);
    if text.trim().is_empty() {
        return "> *(no text)*".to_owned();
    }
    text.lines()
        .map(|l| format!("> {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What a moderator is told when the host refuses an action.
pub fn refused(what: &str, e: &HostError, permission: &str) -> String {
    match e.code.as_str() {
        "FORBIDDEN" => format!(
            "I couldn't {what}: the host refused. My highest role must be above theirs, and I \
             need the {permission} permission."
        ),
        "NOT_GRANTED" => {
            format!("I couldn't {what}: the owner hasn't granted me what it needs ({permission}).")
        }
        "CONFLICT" => format!("I couldn't {what}: it is already done, or not possible now."),
        "NOT_FOUND" => format!("I couldn't {what}: I can't find them."),
        code => format!("I couldn't {what} ({code})."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_and_cuts() {
        assert_eq!(quote("a\nb"), "> a\n> b");
        assert_eq!(quote(" "), "> *(no text)*");
        let long = "x".repeat(QUOTE_MAX + 50);
        assert_eq!(quote(&long).chars().count(), QUOTE_MAX + 2);
        assert_eq!(cut("abc", 2), "a…");
        assert_eq!(cut("ab", 2), "ab");
    }

    #[test]
    fn refusals_read_as_sentences() {
        let e = HostError {
            code: "FORBIDDEN".into(),
            detail: None,
            retry_after_ms: None,
        };
        let text = refused("ban them", &e, "Ban members");
        assert!(text.starts_with("I couldn't ban them"));
        assert!(text.contains("Ban members"));
    }
}
