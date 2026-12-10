//! What the owner set up (`/mod-settings`), and members' warnings. No host calls here.

use serde::{Deserialize, Serialize};

/// The default timeout when warnings escalate: one hour.
pub const ESCALATE_SECS_DEFAULT: u64 = 3600;
/// The most warnings kept per member (the oldest go first).
pub const WARNINGS_KEPT: usize = 100;
/// The longest reason the host takes (`REASON_MAX`).
pub const REASON_MAX: usize = 512;

const fn yes() -> bool {
    true
}

const fn escalate_secs_default() -> u64 {
    ESCALATE_SECS_DEFAULT
}

/// The settings, stored under `settings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// The mod-log channel; none means no log.
    pub log_channel: Option<String>,
    /// Its name when it was picked, for messages to moderators.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_channel_name: Option<String>,
    /// The owner, as learned from the last use of the owner-only `/mod-settings`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Every this-many warnings time the member out; 0 is off.
    #[serde(default)]
    pub escalate_at: u32,
    /// For how long, in seconds.
    #[serde(default = "escalate_secs_default")]
    pub escalate_secs: u64,
    /// Whether members get a direct message when warned, timed out, kicked or banned.
    #[serde(default = "yes")]
    pub notify: bool,
    /// Whether edits are logged, with the text before and after.
    #[serde(default = "yes")]
    pub log_edits: bool,
    /// Whether deleted messages are logged (who wrote them and where; never the text).
    #[serde(default = "yes")]
    pub log_deletes: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            log_channel: None,
            log_channel_name: None,
            owner: None,
            escalate_at: 0,
            escalate_secs: ESCALATE_SECS_DEFAULT,
            notify: true,
            log_edits: true,
            log_deletes: true,
        }
    }
}

impl Settings {
    /// How to name the mod-log channel to moderators.
    #[must_use]
    pub fn log_label(&self) -> String {
        match (&self.log_channel, &self.log_channel_name) {
            (None, _) => "off".to_owned(),
            (Some(_), Some(name)) => format!("#{name}"),
            (Some(id), None) => zaun_bot::mention::channel(id),
        }
    }
}

/// One warning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warning {
    /// Its number for this member: 1, 2, 3, … (never reused).
    pub id: u32,
    /// Why.
    pub reason: String,
    /// The moderator who gave it.
    pub by: String,
    /// When (ms).
    pub at: u64,
}

/// A member's warnings, stored under `warns:<member id>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warnings {
    /// The number the next warning gets.
    pub next: u32,
    /// The warnings, oldest first.
    pub list: Vec<Warning>,
}

impl Warnings {
    /// Adds a warning; returns its number.
    pub fn add(&mut self, reason: &str, by: &str, at: u64) -> u32 {
        self.next = self.next.max(1);
        let id = self.next;
        self.next += 1;
        self.list.push(Warning {
            id,
            reason: reason.to_owned(),
            by: by.to_owned(),
            at,
        });
        let extra = self.list.len().saturating_sub(WARNINGS_KEPT);
        self.list.drain(..extra);
        id
    }

    /// Removes warning `id`; whether there was one.
    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.list.len();
        self.list.retain(|w| w.id != id);
        self.list.len() != before
    }
}

/// Whether the `count`-th warning times the member out, with escalation every `at` warnings.
#[must_use]
pub fn escalates(count: usize, at: u32) -> bool {
    let at = usize::try_from(at).unwrap_or(usize::MAX);
    at > 0 && count > 0 && count.is_multiple_of(at)
}

/// Checks a reason a moderator typed: trimmed, and at most [`REASON_MAX`] characters.
///
/// # Errors
/// A sentence for the moderator.
pub fn check_reason(text: Option<&str>) -> Result<Option<String>, String> {
    let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    if text.chars().count() > REASON_MAX {
        return Err(format!("keep the reason under {REASON_MAX} characters"));
    }
    Ok(Some(text.to_owned()))
}

/// The seconds of messages a ban deletes, from the `delete_messages` choice.
#[must_use]
pub fn ban_delete_secs(choice: Option<&str>) -> Option<u32> {
    match choice {
        Some("1h") => Some(3600),
        Some("1d") => Some(86_400),
        Some("7d") => Some(604_800),
        _ => None,
    }
}

/// A member id from what a moderator typed or picked: an id, or a mention `<@id>`.
#[must_use]
pub fn member_id(text: &str) -> Option<String> {
    let t = text.trim();
    let t = t
        .strip_prefix("<@")
        .and_then(|r| r.strip_suffix('>'))
        .map_or(t, |r| r.trim_start_matches('!'));
    zaun_bot::mention::is_id(t).then(|| t.to_owned())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn warnings_are_numbered_and_bounded() {
        let mut w = Warnings::default();
        assert_eq!(w.add("spam", "m", 1), 1);
        assert_eq!(w.add("rude", "m", 2), 2);
        assert!(w.remove(1));
        assert!(!w.remove(1));
        // Numbers are never reused.
        assert_eq!(w.add("again", "m", 3), 3);
        assert_eq!(w.list.iter().map(|x| x.id).collect::<Vec<_>>(), [2, 3]);
        for i in 0..200 {
            w.add("x", "m", i);
        }
        assert_eq!(w.list.len(), WARNINGS_KEPT);
        assert_eq!(w.list.last().map(|x| x.id), Some(203));
    }

    #[test]
    fn escalation_every_n() {
        assert!(!escalates(3, 0));
        assert!(!escalates(2, 3));
        assert!(escalates(3, 3));
        assert!(!escalates(4, 3));
        assert!(escalates(6, 3));
        assert!(escalates(1, 1));
    }

    #[test]
    fn reasons_and_choices() {
        assert_eq!(check_reason(None).unwrap(), None);
        assert_eq!(check_reason(Some("  ")).unwrap(), None);
        assert_eq!(
            check_reason(Some(" spam ")).unwrap().as_deref(),
            Some("spam")
        );
        assert!(check_reason(Some(&"x".repeat(REASON_MAX + 1))).is_err());
        assert_eq!(ban_delete_secs(Some("1d")), Some(86_400));
        assert_eq!(ban_delete_secs(Some("none")), None);
    }

    #[test]
    fn member_ids_from_text() {
        let id = "AAAAAAAAAAAAAAAAAAAAAA";
        assert_eq!(member_id(id).as_deref(), Some(id));
        assert_eq!(member_id(&format!("<@{id}>")).as_deref(), Some(id));
        assert_eq!(member_id(&format!(" <@!{id}> ")).as_deref(), Some(id));
        assert_eq!(member_id("someone"), None);
    }

    #[test]
    fn settings_default_and_round_trip() {
        let s: Settings = serde_json::from_str(r#"{"log_channel":null}"#).unwrap();
        assert_eq!(s, Settings::default());
        assert!(s.notify && s.log_edits && s.log_deletes);
        assert_eq!(s.log_label(), "off");
        let s = Settings {
            log_channel: Some("C".into()),
            log_channel_name: Some("mod-log".into()),
            escalate_at: 3,
            ..Settings::default()
        };
        let back: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert_eq!(back.log_label(), "#mod-log");
    }
}
