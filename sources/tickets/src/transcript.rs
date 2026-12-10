//! A ticket's transcript: its channel's messages, oldest first, as a Markdown file for the
//! log channel (and the opener, when the community wants). Only the text is kept; files are
//! named, not copied. No host calls here.

use crate::model::{Ticket, tag};

/// The most messages a transcript holds; older ones are counted, not written.
pub const MESSAGES_MAX: usize = 5000;

/// One message of the ticket's channel, as the transcript needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// When it was sent (ms).
    pub at: u64,
    /// Its author's name (or id, when the name is not known).
    pub author: String,
    pub bot: bool,
    pub text: String,
    /// Its embeds' titles and descriptions, as `title: description`.
    pub embeds: Vec<String>,
    /// Its files' names.
    pub files: Vec<String>,
    pub edited: bool,
}

/// `ticket-0042.md`.
#[must_use]
pub fn file_name(number: u32) -> String {
    format!("ticket-{number:04}.md")
}

/// Every line of a block of text after the first, indented to sit under its message.
fn indent(text: &str) -> String {
    text.lines().collect::<Vec<_>>().join("\n  ")
}

/// The transcript of `t`: a header (type, opener, reason, who claimed and closed it), then
/// `lines` (oldest first; `skipped` older messages were left out).
#[must_use]
pub fn render(
    t: &Ticket,
    kind: &str,
    names: &dyn Fn(&str) -> String,
    lines: &[Line],
    skipped: usize,
) -> String {
    let mut out = format!(
        "# Ticket {} · {kind}\n\n- Opened by {} ({}) on {}\n- Reason: {}\n",
        tag(t.number),
        t.opener_name,
        t.opener,
        clock(t.opened_at),
        indent(&t.reason)
    );
    if let Some(c) = &t.claimed_by {
        out.push_str(&format!("- Claimed by {}\n", names(c)));
    }
    if !t.added.is_empty() {
        let added: Vec<String> = t.added.iter().map(|m| names(m)).collect();
        out.push_str(&format!("- Also in it: {}\n", added.join(", ")));
    }
    if let (Some(by), Some(at)) = (&t.closed_by, t.closed_at) {
        out.push_str(&format!("- Closed by {} on {}", names(by), clock(at)));
        if let Some(r) = &t.close_reason {
            out.push_str(&format!(": {}", indent(r)));
        }
        out.push('\n');
    }
    out.push_str(&format!("- {} messages\n\n---\n\n", lines.len() + skipped));
    if skipped > 0 {
        out.push_str(&format!(
            "({skipped} older messages are not in this transcript.)\n\n"
        ));
    }
    for l in lines {
        let who = if l.bot {
            format!("{} [bot]", l.author)
        } else {
            l.author.clone()
        };
        let edited = if l.edited { " (edited)" } else { "" };
        out.push_str(&format!("**{who}** · {}{edited}\n", clock(l.at)));
        if !l.text.trim().is_empty() {
            out.push_str(&format!("  {}\n", indent(l.text.trim())));
        }
        for e in &l.embeds {
            out.push_str(&format!("  > {}\n", indent(e)));
        }
        for f in &l.files {
            out.push_str(&format!("  [file: {f}]\n"));
        }
        out.push('\n');
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Status;

    fn ticket() -> Ticket {
        Ticket {
            number: 42,
            channel: "c".into(),
            kind: "support".into(),
            opener: "o".into(),
            opener_name: "Alice".into(),
            reason: "I can't log in\nsince yesterday".into(),
            opened_at: 1_796_774_400_000,
            status: Status::Closed,
            added: vec!["a".into()],
            claimed_by: Some("s".into()),
            closed_by: Some("s".into()),
            close_reason: Some("fixed".into()),
            closed_at: Some(1_796_778_000_000),
            welcome: None,
        }
    }

    fn line(author: &str, text: &str) -> Line {
        Line {
            at: 1_796_774_460_000,
            author: author.into(),
            bot: false,
            text: text.into(),
            embeds: Vec::new(),
            files: Vec::new(),
            edited: false,
        }
    }

    #[test]
    fn a_transcript_has_the_header_then_each_message() {
        let names = |id: &str| match id {
            "s" => "Sam".to_owned(),
            other => other.to_owned(),
        };
        let mut welcome = line("Tickets", "");
        welcome.bot = true;
        welcome.embeds.push("Ticket #0042: Your reason".into());
        let mut shot = line("Alice", "here:\nsee the file");
        shot.files.push("shot.png".into());
        shot.edited = true;
        let text = render(&ticket(), "Support", &names, &[welcome, shot], 3);
        assert!(text.starts_with("# Ticket #0042 · Support\n\n- Opened by Alice (o) on 2026-12-09 00:00 UTC\n- Reason: I can't log in\n  since yesterday\n"));
        assert!(text.contains("- Claimed by Sam\n- Also in it: a\n- Closed by Sam on 2026-12-09 01:00 UTC: fixed\n- 5 messages\n"));
        assert!(text.contains("(3 older messages are not in this transcript.)"));
        assert!(
            text.contains(
                "**Tickets [bot]** · 2026-12-09 00:01 UTC\n  > Ticket #0042: Your reason\n"
            )
        );
        assert!(text.contains("**Alice** · 2026-12-09 00:01 UTC (edited)\n  here:\n  see the file\n  [file: shot.png]\n"));
        assert_eq!(file_name(42), "ticket-0042.md");
    }

    #[test]
    fn clock_reads_utc() {
        assert_eq!(clock(0), "1970-01-01 00:00 UTC");
        assert_eq!(clock(951_782_400_000), "2000-02-29 00:00 UTC");
    }
}
