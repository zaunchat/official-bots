//! What Tickets 1.0 kept, read once when 2.0 first starts, and how it becomes 2.0's.
//!
//! 1.0 had no ticket channels: each ticket was a direct message with the bot, copied to one
//! staff channel. Its open tickets can't move into channels (their conversation is in
//! direct messages), so they are closed: each member is told, the staff card says so, and the
//! transcript goes to the log channel as before. The settings carry over where they mean the
//! same: the staff role, the log channel, the limit, and the categories, which become ticket
//! types (with no category channel until the staff pick one). No host calls here.

use serde::Deserialize;

use crate::model::{Settings, slug};
use zaun_bot::time::utc as clock;

/// 1.0's settings, under `settings`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct OldSettings {
    #[serde(default)]
    pub staff_channel: Option<String>,
    #[serde(default)]
    pub staff_role: Option<String>,
    #[serde(default)]
    pub log_channel: Option<String>,
    #[serde(default)]
    pub limit: Option<u8>,
    #[serde(default)]
    pub categories: Vec<String>,
}

/// One line of a 1.0 ticket's conversation.
#[derive(Debug, Clone, Deserialize)]
pub struct OldLine {
    pub at: u64,
    #[serde(default)]
    pub name: String,
    /// `member`, `staff` or `note`.
    pub side: String,
    pub text: String,
}

/// A 1.0 ticket, under `ticket:<number>` while it was open.
#[derive(Debug, Clone, Deserialize)]
pub struct OldTicket {
    pub number: u32,
    pub opener: String,
    #[serde(default)]
    pub opener_name: String,
    #[serde(default)]
    pub added: Vec<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub reason: String,
    /// Its card in the staff channel.
    #[serde(default)]
    pub card: Option<String>,
    #[serde(default)]
    pub transcript: Vec<OldLine>,
    #[serde(default)]
    pub dropped: u32,
}

impl OldTicket {
    /// Everyone on the member side.
    #[must_use]
    pub fn members(&self) -> Vec<String> {
        std::iter::once(self.opener.clone())
            .chain(self.added.iter().cloned())
            .collect()
    }

    /// Its transcript, as 1.0 wrote it, ending with why it closed.
    #[must_use]
    pub fn transcript_text(&self, closed_at: u64) -> String {
        let mut out = format!(
            "Ticket #{:04}{}\nOpened by {} ({})\nReason: {}\n\n",
            self.number,
            self.category
                .as_deref()
                .map(|c| format!(" · {c}"))
                .unwrap_or_default(),
            self.opener_name,
            self.opener,
            self.reason
        );
        for l in &self.transcript {
            let when = clock(l.at);
            if l.side == "note" {
                out.push_str(&format!("[{when}] -- {}\n", l.text));
            } else {
                out.push_str(&format!("[{when}] {} ({}): {}\n", l.name, l.side, l.text));
            }
        }
        if self.dropped > 0 {
            out.push_str(&format!(
                "\n({} later lines were not kept.)\n",
                self.dropped
            ));
        }
        out.push_str(&format!(
            "[{}] -- closed: Tickets 2.0 moved tickets into private channels\n",
            clock(closed_at)
        ));
        out
    }
}

/// 2.0's settings from 1.0's: the staff role becomes the shared staff role, the categories
/// become ticket types (`Support` when there were none), the log channel and the limit stay.
#[must_use]
pub fn settings(old: &OldSettings) -> Settings {
    let mut s = Settings {
        staff_role: old.staff_role.clone(),
        log_channel: old.log_channel.clone(),
        limit: old.limit.unwrap_or(1).clamp(1, crate::model::LIMIT_MAX),
        ..Settings::default()
    };
    for name in &old.categories {
        if !slug(name, 20).is_empty() {
            let _ = s.set_type(name, None, None);
        }
    }
    if s.types.is_empty() {
        let _ = s.set_type("Support", None, None);
    }
    s
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn old_settings_become_types_and_a_shared_staff_role() {
        let old: OldSettings = serde_json::from_str(
            r#"{"staff_channel":"S","staff_channel_name":"staff","staff_role":"R",
                "log_channel":"L","limit":3,"categories":["Support","Ban appeal"]}"#,
        )
        .unwrap();
        let s = settings(&old);
        assert_eq!(s.staff_role.as_deref(), Some("R"));
        assert_eq!(s.log_channel.as_deref(), Some("L"));
        assert_eq!(s.limit, 3);
        let keys: Vec<&str> = s.types.iter().map(|t| t.key.as_str()).collect();
        assert_eq!(keys, ["support", "ban-appeal"]);
        assert!(s.types.iter().all(|t| t.category.is_none()));
        let bare = settings(&serde_json::from_str("{}").unwrap());
        assert_eq!(bare.types[0].name, "Support");
        assert_eq!(bare.limit, 1);
    }

    #[test]
    fn an_old_ticket_reads_and_says_why_it_closed() {
        let t: OldTicket = serde_json::from_str(
            r#"{"number":7,"opener":"o","opener_name":"Alice","added":["b"],"category":"Support",
                "reason":"help","opened_at":0,"card":"m1","staff_messages":["m1"],"relays":[],
                "transcript":[{"at":0,"name":"","side":"note","text":"opened"},
                              {"at":60000,"author":"o","name":"Alice","side":"member","text":"hi","source":"x"}],
                "dropped":0}"#,
        )
        .unwrap();
        assert_eq!(t.members(), ["o", "b"]);
        let text = t.transcript_text(120_000);
        assert!(text.starts_with("Ticket #0007 · Support\nOpened by Alice (o)\nReason: help\n\n"));
        assert!(text.contains("[1970-01-01 00:00 UTC] -- opened\n"));
        assert!(text.contains("[1970-01-01 00:01 UTC] Alice (member): hi\n"));
        assert!(text.ends_with(
            "[1970-01-01 00:02 UTC] -- closed: Tickets 2.0 moved tickets into private channels\n"
        ));
    }
}
