//! A message in the staff channel. When it replies to a ticket's card or to a message copied
//! from a ticket, it is the staff's answer: it is copied to the ticket's members and 📨 says
//! so (or a reply says why it couldn't be). Any other message stays among the staff.

use zaun_bot::prelude::*;

use super::display_name;
use crate::Tickets;
use crate::relay::{self, DELIVERED};

pub fn handle(bot: &mut Tickets, message: &Message) {
    let Some(reply_to) = message.reply_to.as_deref() else {
        return; // staff talk among themselves
    };
    let Some(number) = bot
        .open
        .values()
        .find(|t| t.owns_staff_message(reply_to))
        .map(|t| t.number)
    else {
        return;
    };
    let text = relay::text_of(message);
    if text.is_empty() {
        return;
    }
    let name = display_name(&message.author_id);
    match relay::staff_reply(
        bot,
        number,
        (&message.author_id, &name),
        &text,
        &message.message_id,
    ) {
        Ok(_) => {
            let _ = message.react(DELIVERED);
        }
        Err(why) => {
            let _ = message.reply(
                Reply::new()
                    .content(format!("Not delivered: {why}."))
                    .silent(),
            );
        }
    }
}
