//! The bot's cards, panels and longer messages, kept apart from the logic so they read as a
//! whole.

use zaun_bot::prelude::*;

use crate::components::{claim, close, open};
use crate::model::{Settings, Ticket, tag};

/// An open ticket, the panel, and a ticket opening in the log.
pub const VIOLET: u32 = 0x0070_48e8;
/// A ticket closing in the log.
pub const GREEN: u32 = 0x002f_9e44;
/// A ticket claimed in the log.
pub const ORANGE: u32 = 0x00f0_8c00;
/// A closed ticket's card.
const GRAY: u32 = 0x0086_8e96;

/// `text`, cut to `max` characters with `…` when it is longer.
pub fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut s: String = text.chars().take(max.saturating_sub(1)).collect();
    s.push('…');
    s
}

/// The ticket's card in the staff channel: who opened it and why, who is in it and who
/// claimed it, with the Claim and Close buttons until `closed` says how it closed.
pub fn card(t: &Ticket, closed: Option<&str>) -> Reply {
    let mut lines = vec![
        format!("**Opened by:** {}", mention::member(&t.opener)),
        format!("**Reason:** {}", cut(&t.reason, 1000)),
    ];
    if let Some(c) = &t.category {
        lines.insert(1, format!("**Category:** {c}"));
    }
    if !t.added.is_empty() {
        let added: Vec<String> = t.added.iter().map(|m| mention::member(m)).collect();
        lines.push(format!("**Also in it:** {}", added.join(", ")));
    }
    lines.push(match &t.claimed_by {
        Some(s) => format!("**Claimed by:** {}", mention::member(s)),
        None => "**Claimed by:** nobody yet".to_owned(),
    });
    let (title, color) = match closed {
        Some(how) => {
            lines.push(format!("**Closed:** {how}"));
            (format!("Ticket {} (closed)", tag(t.number)), GRAY)
        }
        None => (format!("Ticket {}", tag(t.number)), VIOLET),
    };
    let embed = EmbedBuilder::new()
        .title(title)
        .color(color)
        .description(lines.join("\n"))
        .footer("Reply to this card, or to a member's message, to answer them.")
        .timestamp(t.opened_at);
    let reply = Reply::new().embed(embed);
    if closed.is_some() {
        return reply;
    }
    reply.row(ActionRow::buttons([
        Button::primary(claim::id(t.number), "Claim").disabled(t.claimed_by.is_some()),
        Button::danger(close::id(t.number), "Close"),
    ]))
}

/// The first direct message of a ticket, to the member who opened it.
pub fn welcome(number: u32, reason: &str) -> Reply {
    Reply::new()
        .embed(
            EmbedBuilder::new()
                .title(format!("Ticket {} is open", tag(number)))
                .color(VIOLET)
                .description(format!(
                    "**Your reason:** {}\n\nWrite here: everything you send in this \
                     conversation goes to the staff, and their answers come back here. Only \
                     the staff can read it. Files are not passed on.",
                    cut(reason, 1000)
                )),
        )
        .row(ActionRow::buttons([Button::danger(
            close::id(number),
            "Close ticket",
        )]))
}

/// The panel members open tickets from (`/tickets panel`).
pub fn panel(title: &str, text: &str) -> Reply {
    Reply::new()
        .embed(
            EmbedBuilder::new()
                .title(cut(title, 200))
                .description(cut(text, 2000))
                .color(VIOLET),
        )
        .row(ActionRow::buttons([Button::primary(
            open::BUTTON,
            "Open a ticket",
        )
        .emoji("🎫")]))
}

/// `/tickets show`: the settings, and how many tickets are open.
pub fn settings(s: &Settings, open: usize) -> String {
    let role = s
        .staff_role
        .as_deref()
        .map_or("none".to_owned(), mention::role);
    let cats = if s.categories.is_empty() {
        "none".to_owned()
    } else {
        s.categories.join(", ")
    };
    format!(
        "**Staff channel:** {}\n**Staff role mentioned:** {role}\n**Log channel:** {}\n\
         **Open tickets per member:** {}\n**Categories:** {cats}\n**Open now:** {}",
        s.staff_label(),
        s.log_label(),
        s.limit,
        open
    )
}

/// One ticket in `/ticket list`.
pub fn list_line(t: &Ticket) -> String {
    format!(
        "**{}** {}· {} · {}",
        tag(t.number),
        t.category
            .as_deref()
            .map(|c| format!("{c} "))
            .unwrap_or_default(),
        mention::member(&t.opener),
        t.claimed_by
            .as_deref()
            .map_or("unclaimed".to_owned(), |s| format!(
                "claimed by {}",
                mention::member(s)
            ))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket() -> Ticket {
        Ticket {
            number: 7,
            opener: "o".into(),
            opener_name: "Opener".into(),
            added: vec!["a".into()],
            category: Some("Support".into()),
            reason: "help".into(),
            opened_at: 0,
            claimed_by: None,
            card: None,
            staff_messages: Vec::new(),
            relays: Vec::new(),
            transcript: Vec::new(),
            dropped: 0,
        }
    }

    #[test]
    fn the_card_shows_the_ticket_and_its_buttons_until_closed() {
        let open = card(&ticket(), None).build();
        let e = &open.embeds[0];
        assert_eq!(e.title.as_deref(), Some("Ticket #0007"));
        let d = e.description.clone().unwrap_or_default();
        assert!(d.contains("**Category:** Support"));
        assert!(d.contains("**Also in it:** <@a>"));
        assert!(d.contains("nobody yet"));
        assert_eq!(open.components.len(), 1);
        let closed = card(&ticket(), Some("by Staff (staff)")).build();
        assert_eq!(
            closed.embeds[0].title.as_deref(),
            Some("Ticket #0007 (closed)")
        );
        assert!(closed.components.is_empty());
    }

    #[test]
    fn cut_keeps_short_text() {
        assert_eq!(cut("abc", 3), "abc");
        assert_eq!(cut("abcd", 3), "ab…");
    }
}
