//! The bot's panels, ticket messages and log entries, kept apart from the logic so they read
//! as a whole. The buttons' ids are named in `components`.

use zaun_bot::prelude::*;

use crate::components::ids;
use crate::model::{Naming, Settings, Status, Ticket, TicketType, tag};

/// The panel, an open ticket, and a ticket opening in the log.
pub const VIOLET: u32 = 0x0070_48e8;
/// A ticket closing in the log.
pub const GREEN: u32 = 0x002f_9e44;
/// A ticket claimed or reopened.
pub const ORANGE: u32 = 0x00f0_8c00;
/// A closed ticket.
pub const GRAY: u32 = 0x0086_8e96;
/// A ticket being deleted.
pub const RED: u32 = 0x00e0_3131;

/// `<#id>`: a channel, as a link.
pub fn channel(id: &str) -> String {
    format!("<#{id}>")
}

/// `text`, cut to `max` characters with `…` when it is longer.
pub fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut s: String = text.chars().take(max.saturating_sub(1)).collect();
    s.push('…');
    s
}

/// The panel members open tickets from: one button per type (one `label` button when
/// there is a single type).
pub fn panel(title: &str, text: &str, label: Option<&str>, types: &[TicketType]) -> Reply {
    let buttons: Vec<Button> = types
        .iter()
        .map(|t| {
            let name = match (label, types.len()) {
                (Some(l), 1) => l.to_owned(),
                _ => t.name.clone(),
            };
            Button::primary(ids::open(&t.key), cut(&name, 80)).emoji("🎫")
        })
        .collect();
    Reply::new()
        .embed(
            EmbedBuilder::new()
                .title(cut(title, 200))
                .description(cut(text, 2000))
                .color(VIOLET),
        )
        .row(ActionRow::buttons(buttons))
}

/// The ticket's first message in its channel: who opened it and why, pinging the opener
/// and the staff, with Close and Claim.
pub fn welcome(t: &Ticket, kind: &str, staff: &[String]) -> Reply {
    let mut pings = vec![mention::member(&t.opener)];
    pings.extend(staff.iter().map(|r| mention::role(r)));
    let mut reply = Reply::new()
        .content(pings.join(" "))
        .mention_member(t.opener.clone());
    for r in staff {
        reply = reply.mention_role(r.clone());
    }
    reply.embed(card(t, kind)).row(ActionRow::buttons([
        Button::danger(ids::close(t.number), "Close")
            .emoji("🔒")
            .disabled(t.status != Status::Open),
        Button::secondary(ids::claim(t.number), "Claim")
            .emoji("🙋")
            .disabled(t.claimed_by.is_some() || t.status != Status::Open),
    ]))
}

/// The ticket's card: its reason, who is in it, who claimed it.
fn card(t: &Ticket, kind: &str) -> EmbedBuilder {
    let mut lines = vec![
        format!("**Opened by:** {}", mention::member(&t.opener)),
        format!("**Reason:** {}", cut(&t.reason, 1000)),
    ];
    if !t.added.is_empty() {
        let added: Vec<String> = t.added.iter().map(|m| mention::member(m)).collect();
        lines.push(format!("**Also in it:** {}", added.join(", ")));
    }
    lines.push(match &t.claimed_by {
        Some(s) => format!("**Claimed by:** {}", mention::member(s)),
        None => "**Claimed by:** nobody yet".to_owned(),
    });
    EmbedBuilder::new()
        .title(format!("Ticket {} · {kind}", tag(t.number)))
        .color(if t.status == Status::Open {
            VIOLET
        } else {
            GRAY
        })
        .description(lines.join("\n"))
        .footer("The staff will be with you soon. Close the ticket when you're done.")
        .timestamp(t.opened_at)
}

/// Asks whoever pressed Close to confirm.
pub fn confirm_close(number: u32) -> Reply {
    Reply::new()
        .content(format!("Close ticket {}?", tag(number)))
        .row(ActionRow::buttons([Button::danger(
            ids::close_yes(number),
            "Close it",
        )]))
}

/// Posted in the channel when it closes: who closed it, and the staff's buttons.
pub fn closed(t: &Ticket) -> Reply {
    let by = t
        .closed_by
        .as_deref()
        .map_or_else(String::new, |b| format!(" by {}", mention::member(b)));
    let why = t
        .close_reason
        .as_deref()
        .map(|r| format!("\n**Reason:** {}", cut(r, 500)))
        .unwrap_or_default();
    Reply::new()
        .embed(
            EmbedBuilder::new()
                .title(format!("Ticket {} closed", tag(t.number)))
                .color(GRAY)
                .description(format!(
                    "Closed{by}.{why}\n\nIts members can still read it. Staff: reopen it, \
                     save its transcript, or delete the channel."
                )),
        )
        .row(ActionRow::buttons([
            Button::secondary(ids::reopen(t.number), "Reopen").emoji("🔓"),
            Button::secondary(ids::transcript(t.number), "Transcript").emoji("📄"),
            Button::danger(ids::delete(t.number), "Delete").emoji("⛔"),
        ]))
}

/// A short notice in the ticket's channel.
pub fn notice(color: u32, text: impl Into<String>) -> Reply {
    Reply::new().embed(EmbedBuilder::new().color(color).description(text.into()))
}

/// An entry in the log channel.
pub fn log_entry(title: &str, color: u32, lines: &[String]) -> EmbedBuilder {
    EmbedBuilder::new()
        .title(title)
        .color(color)
        .description(lines.join("\n"))
}

/// `/tickets show`: the settings and how many tickets there are.
pub fn settings(s: &Settings, open: usize, closed: usize) -> String {
    let role = |r: Option<&String>| r.map_or("none".to_owned(), |r| mention::role(r));
    let types = if s.types.is_empty() {
        "none yet: `/tickets setup` makes one".to_owned()
    } else {
        s.types
            .iter()
            .map(|t| {
                format!(
                    "\n- **{}**: category {}, staff {}",
                    t.name,
                    t.category.as_deref().map_or("not set".to_owned(), channel),
                    role(t.staff_role.as_ref())
                )
            })
            .collect()
    };
    let naming = match s.naming {
        Naming::Number => "ticket-0042",
        Naming::Name => "ticket-<name>",
    };
    format!(
        "**Types:** {types}\n**Staff for every type:** {}\n**Log channel:** {}\n\
         **Channel names:** {naming}\n**Open tickets per member and type:** {}\n\
         **Transcript to the opener:** {}\n**Tickets now:** {open} open, {closed} closed",
        role(s.staff_role.as_ref()),
        s.log_channel
            .as_deref()
            .map_or("not set".to_owned(), channel),
        s.limit,
        if s.dm_transcript { "yes" } else { "no" },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket() -> Ticket {
        Ticket {
            number: 7,
            channel: "c".into(),
            kind: "support".into(),
            opener: "o".into(),
            opener_name: "Opener".into(),
            reason: "help".into(),
            opened_at: 0,
            status: Status::Open,
            added: vec!["a".into()],
            claimed_by: None,
            closed_by: None,
            close_reason: None,
            closed_at: None,
            welcome: None,
        }
    }

    #[test]
    fn the_welcome_pings_and_shows_the_ticket() {
        let open = welcome(&ticket(), "Support", &["R".into()]).build();
        assert_eq!(open.content.as_deref(), Some("<@o> <@&R>"));
        let e = &open.embeds[0];
        assert_eq!(e.title.as_deref(), Some("Ticket #0007 · Support"));
        let d = e.description.clone().unwrap_or_default();
        assert!(d.contains("**Also in it:** <@a>"));
        assert!(d.contains("nobody yet"));
        assert_eq!(open.components.len(), 1);
    }

    #[test]
    fn a_panel_has_a_button_per_type() {
        let t = |k: &str| TicketType {
            key: k.into(),
            name: k.to_uppercase(),
            category: None,
            staff_role: None,
        };
        let one = panel("Help", "Press", Some("Open a ticket"), &[t("support")]).build();
        assert_eq!(one.components.len(), 1);
        let many = panel("Help", "Press", Some("ignored"), &[t("a"), t("b")]).build();
        assert_eq!(many.embeds[0].title.as_deref(), Some("Help"));
    }

    #[test]
    fn a_closed_notice_names_who_closed_it() {
        let mut t = ticket();
        t.closed_by = Some("s".into());
        t.close_reason = Some("solved".into());
        let n = closed(&t).build();
        let d = n.embeds[0].description.clone().unwrap_or_default();
        assert!(d.starts_with("Closed by <@s>.\n**Reason:** solved"));
    }

    #[test]
    fn cut_keeps_short_text() {
        assert_eq!(cut("abc", 3), "abc");
        assert_eq!(cut("abcd", 3), "ab…");
    }
}
