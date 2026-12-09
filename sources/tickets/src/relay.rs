//! Copying messages between the two sides of a ticket: the members' direct messages with the
//! bot, and the staff channel. Each copy is remembered (a [`Relay`]), so a reply to it finds
//! its ticket and deleting the original deletes the copy too. Files are not copied; a note
//! says one was sent.

use zaun_bot::messages;
use zaun_bot::prelude::*;

use crate::model::{Line, Relay, Side, Ticket, tag};
use crate::text::cut;
use crate::{Tickets, now, store};

/// The reaction on a message that was passed on.
pub const DELIVERED: &str = "📨";
/// The longest text copied in one message.
pub const MAX: usize = 3800;

/// A message's text for copying: its words, and a note for each file (files are not copied).
pub fn text_of(message: &Message) -> String {
    let mut text = message.content.trim().to_owned();
    for a in &message.attachments {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&format!("*[a file, not copied: {}]*", a.name));
    }
    cut(&text, MAX)
}

/// A direct message to each of the ticket's members but `except`: the copies made (channel,
/// message), and the members who couldn't be reached.
pub fn tell_members(
    t: &Ticket,
    text: &str,
    except: Option<&str>,
) -> (Vec<(String, String)>, Vec<String>) {
    let mut sent = Vec::new();
    let mut failed = Vec::new();
    for m in t.members() {
        if except == Some(m.as_str()) {
            continue;
        }
        match messages::dm(&m, &Reply::new().content(text.to_owned()).build()) {
            Ok((channel, id)) => sent.push((channel, id)),
            Err(e) => {
                log_info!("ticket {} not delivered to {m}: {}", t.number, e.code);
                failed.push(m);
            }
        }
    }
    (sent, failed)
}

/// Copies a staff member's answer to the ticket's members (from a reply in the staff channel,
/// or `/ticket reply`); how many got it.
///
/// # Errors
/// Why nobody got it, for the staff.
pub fn staff_reply(
    bot: &mut Tickets,
    number: u32,
    (author, name): (&str, &str),
    text: &str,
    source: &str,
) -> Result<usize, String> {
    let Some(t) = bot.open.get_mut(&number) else {
        return Err(format!("ticket {} is closed", tag(number)));
    };
    let body = format!("**Staff · {}:** {text}", mention::member(author));
    let (sent, failed) = tell_members(t, &cut(&body, MAX + 100), None);
    for (channel, copy) in &sent {
        t.relays.push(Relay {
            source: source.to_owned(),
            channel: channel.clone(),
            copy: copy.clone(),
        });
    }
    t.log(Line {
        at: now(),
        author: Some(author.to_owned()),
        name: name.to_owned(),
        side: Side::Staff,
        text: text.to_owned(),
        source: Some(source.to_owned()),
    });
    let t = t.clone();
    store::save_ticket(&t);
    if sent.is_empty() && !failed.is_empty() {
        return Err("no member of the ticket could be reached by direct message (they may have closed it or turned off messages from bots)".to_owned());
    }
    Ok(sent.len())
}
