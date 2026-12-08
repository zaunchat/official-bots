//! Tickets and the settings, as stored, and the pure rules: numbering, who may do what, where
//! a direct message goes, and the transcript. No host calls here.

use serde::{Deserialize, Serialize};

/// The most open tickets one member may have at once.
pub const LIMIT_MAX: u8 = 3;
/// The most categories.
pub const CATEGORIES_MAX: usize = 10;
/// The most transcript lines kept per ticket; later lines are counted, not kept.
pub const TRANSCRIPT_MAX: usize = 1000;
/// The most members a ticket may have besides its opener.
pub const ADDED_MAX: usize = 10;

const fn one() -> u8 {
    1
}

/// What the community set up, stored under `settings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Where tickets are worked on: the staff, by definition, are those who can see it.
    pub staff_channel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staff_channel_name: Option<String>,
    /// A role mentioned when a ticket opens (it must be mentionable to notify).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staff_role: Option<String>,
    /// Where opens, claims and closes are logged, with the transcript.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_channel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_channel_name: Option<String>,
    /// Open tickets per member.
    #[serde(default = "one")]
    pub limit: u8,
    /// Categories offered when opening a ticket; none means no choice.
    #[serde(default)]
    pub categories: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            staff_channel: None,
            staff_channel_name: None,
            staff_role: None,
            log_channel: None,
            log_channel_name: None,
            limit: 1,
            categories: Vec::new(),
        }
    }
}

fn label(id: Option<&String>, name: Option<&String>) -> String {
    match (id, name) {
        (None, _) => "not set".to_owned(),
        (Some(_), Some(n)) => format!("#{n}"),
        (Some(id), None) => format!("<#{id}>"),
    }
}

impl Settings {
    /// The staff channel, as moderators read it.
    #[must_use]
    pub fn staff_label(&self) -> String {
        label(
            self.staff_channel.as_ref(),
            self.staff_channel_name.as_ref(),
        )
    }

    /// The log channel, as moderators read it.
    #[must_use]
    pub fn log_label(&self) -> String {
        label(self.log_channel.as_ref(), self.log_channel_name.as_ref())
    }
}

/// Reads a list of categories typed as `Support, Report, Appeal`.
///
/// # Errors
/// A sentence for the moderator.
pub fn parse_categories(text: &str) -> Result<Vec<String>, String> {
    let list: Vec<String> = text
        .split([',', '|'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    if list.len() > CATEGORIES_MAX {
        return Err(format!("at most {CATEGORIES_MAX} categories"));
    }
    if let Some(long) = list.iter().find(|c| c.chars().count() > 50) {
        return Err(format!("\"{long}\" is longer than 50 characters"));
    }
    let mut seen = std::collections::HashSet::new();
    if !list.iter().all(|c| seen.insert(c.to_lowercase())) {
        return Err("a category is listed twice".to_owned());
    }
    Ok(list)
}

/// Which side of the conversation a transcript line is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// The opener or a member added to the ticket, in their direct message.
    Member,
    /// The staff, from the staff channel.
    Staff,
    /// What happened (opened, claimed, added, closed).
    Note,
}

/// One line of a ticket's conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// When (ms).
    pub at: u64,
    /// Who wrote it (none for notes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Their name when it was written.
    pub name: String,
    pub side: Side,
    pub text: String,
    /// The message it came from, so it can be dropped if that message is deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// A message the bot copied to the other side: the original and the copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relay {
    /// The original message.
    pub source: String,
    /// Where the copy is (the staff channel, or a member's direct message).
    pub channel: String,
    /// The copy.
    pub copy: String,
}

/// A ticket, stored under `ticket:<number>` while it is open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub number: u32,
    /// Who opened it.
    pub opener: String,
    pub opener_name: String,
    /// Members added to it.
    #[serde(default)]
    pub added: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub reason: String,
    pub opened_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claimed_by: Option<String>,
    /// The ticket's card in the staff channel.
    pub card: Option<String>,
    /// The bot's messages in the staff channel that belong to it (the card and the relayed
    /// messages): a reply to any of them goes to the ticket.
    #[serde(default)]
    pub staff_messages: Vec<String>,
    /// The messages the bot copied between the sides.
    #[serde(default)]
    pub relays: Vec<Relay>,
    #[serde(default)]
    pub transcript: Vec<Line>,
    /// Lines past [`TRANSCRIPT_MAX`], counted.
    #[serde(default)]
    pub dropped: u32,
}

/// `#0007`.
#[must_use]
pub fn tag(number: u32) -> String {
    format!("#{number:04}")
}

impl Ticket {
    /// Everyone on the member side: the opener and the members added.
    #[must_use]
    pub fn members(&self) -> Vec<String> {
        std::iter::once(self.opener.clone())
            .chain(self.added.iter().cloned())
            .collect()
    }

    /// Whether `member` is on the member side.
    #[must_use]
    pub fn has_member(&self, member: &str) -> bool {
        self.opener == member || self.added.iter().any(|m| m == member)
    }

    /// Whether `message` (in the staff channel) belongs to this ticket.
    #[must_use]
    pub fn owns_staff_message(&self, message: &str) -> bool {
        self.staff_messages.iter().any(|m| m == message)
    }

    /// Adds a line to the transcript (or counts it past [`TRANSCRIPT_MAX`]).
    pub fn log(&mut self, line: Line) {
        if self.transcript.len() < TRANSCRIPT_MAX {
            self.transcript.push(line);
        } else {
            self.dropped += 1;
        }
    }

    /// Takes out the lines that came from `message` (deleted by its author); whether any did.
    pub fn forget(&mut self, message: &str) -> bool {
        let before = self.transcript.len();
        self.transcript
            .retain(|l| l.source.as_deref() != Some(message));
        self.transcript.len() != before
    }

    /// The transcript as a text file.
    #[must_use]
    pub fn transcript_text(&self) -> String {
        let mut out = format!(
            "Ticket {}{}\nOpened by {} ({})\nReason: {}\n\n",
            tag(self.number),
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
            match l.side {
                Side::Note => out.push_str(&format!("[{when}] -- {}\n", l.text)),
                side => {
                    let who = if side == Side::Staff {
                        "staff"
                    } else {
                        "member"
                    };
                    out.push_str(&format!("[{when}] {} ({who}): {}\n", l.name, l.text));
                }
            }
        }
        if self.dropped > 0 {
            out.push_str(&format!(
                "\n({} later lines were not kept.)\n",
                self.dropped
            ));
        }
        out
    }
}

/// `2026-12-09 14:05 UTC` for `ms` since the epoch.
#[must_use]
pub fn clock(ms: u64) -> String {
    let secs = ms / 1000;
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let (hh, mm) = ((secs % 86_400) / 3600, (secs % 3600) / 60);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02} UTC")
}

/// Which of a member's open tickets (`open`, oldest first) a direct message goes to: the one
/// whose relayed message it replies to, else the newest.
#[must_use]
pub fn route(open: &[Ticket], reply_to: Option<&str>) -> Option<u32> {
    if let Some(r) = reply_to
        && let Some(t) = open
            .iter()
            .find(|t| t.relays.iter().any(|relay| relay.copy == r))
    {
        return Some(t.number);
    }
    open.last().map(|t| t.number)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn ticket(n: u32, opener: &str) -> Ticket {
        Ticket {
            number: n,
            opener: opener.into(),
            opener_name: opener.to_uppercase(),
            added: Vec::new(),
            category: Some("Support".into()),
            reason: "help".into(),
            opened_at: 0,
            claimed_by: None,
            card: Some("card".into()),
            staff_messages: vec!["card".into()],
            relays: Vec::new(),
            transcript: Vec::new(),
            dropped: 0,
        }
    }

    #[test]
    fn numbers_and_members() {
        assert_eq!(tag(7), "#0007");
        assert_eq!(tag(12_345), "#12345");
        let mut t = ticket(1, "a");
        t.added.push("b".into());
        assert_eq!(t.members(), ["a", "b"]);
        assert!(t.has_member("b") && !t.has_member("c"));
        assert!(t.owns_staff_message("card"));
    }

    #[test]
    fn direct_messages_go_to_the_ticket_they_reply_to_else_the_newest() {
        let mut one = ticket(1, "a");
        one.relays.push(Relay {
            source: "m1".into(),
            channel: "dm".into(),
            copy: "r1".into(),
        });
        let two = ticket(2, "a");
        let open = [one, two];
        assert_eq!(route(&open, Some("r1")), Some(1));
        assert_eq!(route(&open, Some("other")), Some(2));
        assert_eq!(route(&open, None), Some(2));
        assert_eq!(route(&[], None), None);
    }

    #[test]
    fn transcripts_are_bounded_and_drop_deleted_lines() {
        let mut t = ticket(3, "a");
        let line = |text: &str, source: Option<&str>| Line {
            at: 1_796_772_000_000,
            author: Some("a".into()),
            name: "A".into(),
            side: Side::Member,
            text: text.into(),
            source: source.map(str::to_owned),
        };
        t.log(line("hello", Some("m1")));
        t.log(line("oops", Some("m2")));
        assert!(t.forget("m2"));
        assert!(!t.forget("m2"));
        let text = t.transcript_text();
        assert!(text.starts_with("Ticket #0003 · Support\nOpened by A (a)\nReason: help"));
        assert!(text.contains("A (member): hello"));
        assert!(!text.contains("oops"));
        for i in 0..TRANSCRIPT_MAX + 5 {
            t.log(line(&i.to_string(), None));
        }
        assert_eq!(t.transcript.len(), TRANSCRIPT_MAX);
        assert!(
            t.transcript_text()
                .contains("(6 later lines were not kept.)")
        );
    }

    #[test]
    fn clock_reads_utc() {
        assert_eq!(clock(0), "1970-01-01 00:00 UTC");
        assert_eq!(clock(1_796_774_400_000), "2026-12-09 00:00 UTC");
        assert_eq!(clock(951_782_400_000), "2000-02-29 00:00 UTC");
    }

    #[test]
    fn categories() {
        assert_eq!(
            parse_categories("Support, Report | Appeal").unwrap(),
            ["Support", "Report", "Appeal"]
        );
        assert!(parse_categories("").unwrap().is_empty());
        assert!(parse_categories("a, A").is_err());
        let eleven: Vec<String> = (0..11).map(|i| format!("c{i}")).collect();
        assert!(parse_categories(&eleven.join(",")).is_err());
    }

    #[test]
    fn settings_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
        assert_eq!(s.limit, 1);
        assert_eq!(s.staff_label(), "not set");
    }
}
