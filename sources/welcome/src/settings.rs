//! What the owner set up, and how a welcome message is filled in. No host calls here.

use serde::{Deserialize, Serialize};

/// The welcome text until the owner writes one.
pub const DEFAULT_MESSAGE: &str = "Welcome, {member}! 👋 Glad you're here.";
/// The longest message the owner may set.
pub const MAX_MESSAGE_CHARS: usize = 1500;

/// The settings, stored under `settings`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// The channel welcomes go to; none means channel welcomes are off.
    pub channel: Option<String>,
    /// That channel's name when it was picked, for messages to the owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_name: Option<String>,
    /// The channel message; none means [`DEFAULT_MESSAGE`].
    pub message: Option<String>,
    /// A direct message for the new member; none means no direct message.
    pub dm: Option<String>,
}

impl Settings {
    /// The channel message template in use.
    pub fn message(&self) -> &str {
        self.message.as_deref().unwrap_or(DEFAULT_MESSAGE)
    }

    /// How to name the welcome channel to the owner.
    pub fn channel_label(&self) -> String {
        match (&self.channel, &self.channel_name) {
            (None, _) => "off".to_owned(),
            (Some(_), Some(name)) => format!("#{name}"),
            (Some(_), None) => "the channel you picked".to_owned(),
        }
    }

    /// Whether the bot welcomes anyone at all.
    pub fn active(&self) -> bool {
        self.channel.is_some() || self.dm.is_some()
    }
}

/// Fills `{member}` (a mention) and `{name}` (the display name) into `template`. Returns the
/// text and whether it mentions the member, so the message can notify them.
pub fn fill(template: &str, mention: &str, name: &str) -> (String, bool) {
    let mentions = template.contains("{member}");
    (
        template
            .replace("{member}", mention)
            .replace("{name}", name),
        mentions,
    )
}

/// Checks a message the owner typed.
///
/// # Errors
/// A sentence for the owner.
pub fn check_message(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("the message is empty".to_owned());
    }
    if text.chars().count() > MAX_MESSAGE_CHARS {
        return Err(format!("keep it under {MAX_MESSAGE_CHARS} characters"));
    }
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn fills_placeholders_and_reports_the_mention() {
        assert_eq!(
            fill("Hi {member} ({name})", "<@A>", "Ada"),
            ("Hi <@A> (Ada)".to_owned(), true)
        );
        assert_eq!(
            fill("Hi {name}", "<@A>", "Ada"),
            ("Hi Ada".to_owned(), false)
        );
    }

    #[test]
    fn defaults_and_activity() {
        let s = Settings::default();
        assert_eq!(s.message(), DEFAULT_MESSAGE);
        assert!(!s.active());
        let s = Settings {
            dm: Some("hi".into()),
            ..Settings::default()
        };
        assert!(s.active());
    }

    #[test]
    fn messages_are_trimmed_and_bounded() {
        assert_eq!(check_message("  hello ").unwrap(), "hello");
        assert!(check_message("   ").is_err());
        assert!(check_message(&"x".repeat(MAX_MESSAGE_CHARS + 1)).is_err());
    }

    #[test]
    fn round_trips_through_json() {
        let s = Settings {
            channel: Some("C".into()),
            channel_name: Some("general".into()),
            message: None,
            dm: Some("d".into()),
        };
        assert_eq!(s.channel_label(), "#general");
        let back: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }
}
