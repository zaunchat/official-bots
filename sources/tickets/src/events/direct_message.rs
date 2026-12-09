//! A member wrote in their direct message with the bot: it is copied to the staff channel
//! (and to the others added to the ticket), and 📨 says it was passed on.
//!
//! - It goes to the ticket whose copied message it replies to, else the member's newest one.
//! - A member with no open ticket is told how to open one, once per start of the bot.
//! - Files are not copied; a note in the copy says one was sent.

use zaun_bot::messages;
use zaun_bot::prelude::*;

use super::display_name;
use crate::model::{self, Line, Relay, Side, Ticket, tag};
use crate::relay::{self, DELIVERED, tell_members};
use crate::text::cut;
use crate::{Tickets, store};

pub fn handle(bot: &mut Tickets, message: &Message) {
    let author = message.author_id.clone();
    let mine: Vec<Ticket> = bot
        .open
        .values()
        .filter(|t| t.has_member(&author))
        .cloned()
        .collect();
    let Some(number) = model::route(&mine, message.reply_to.as_deref()) else {
        if bot.told.insert(author.clone()) {
            let _ = messages::send(
                &message.channel_id,
                &Reply::new()
                    .content("You have no open ticket. Open one with the button the staff posted in the community.")
                    .build(),
                None,
            );
        }
        return;
    };
    let text = relay::text_of(message);
    if text.is_empty() {
        return;
    }
    let Some(staff) = bot.settings.staff_channel.clone() else {
        return;
    };
    let body = format!("**{} · {}:** {text}", tag(number), mention::member(&author));
    match messages::send(
        &staff,
        &Reply::new().content(cut(&body, relay::MAX + 100)).build(),
        None,
    ) {
        Ok(copy) => {
            if let Some(t) = bot.open.get_mut(&number) {
                t.staff_messages.push(copy.clone());
                t.relays.push(Relay {
                    source: message.message_id.clone(),
                    channel: staff,
                    copy,
                });
                let name = if t.opener == author {
                    t.opener_name.clone()
                } else {
                    display_name(&author)
                };
                t.log(Line {
                    at: message.created_at,
                    author: Some(author.clone()),
                    name,
                    side: Side::Member,
                    text: text.clone(),
                    source: Some(message.message_id.clone()),
                });
                let t = t.clone();
                store::save_ticket(&t);
                // The others added to the ticket see it too.
                let (sent, _) = tell_members(&t, &body, Some(&author));
                if let Some(t) = bot.open.get_mut(&number) {
                    for (channel, copy) in sent {
                        t.relays.push(Relay {
                            source: message.message_id.clone(),
                            channel,
                            copy,
                        });
                    }
                    let t = t.clone();
                    store::save_ticket(&t);
                }
            }
            let _ = message.react(DELIVERED);
        }
        Err(e) => {
            log_info!("ticket message not copied to the staff: {}", e.code);
            let _ = messages::send(
                &message.channel_id,
                &Reply::new()
                    .content(
                        "I couldn't pass that on to the staff just now. Try again in a moment.",
                    )
                    .build(),
                None,
            );
        }
    }
}
