//! A message was deleted. When its author deleted a message of a ticket's conversation, it
//! goes from the other side (the bot's copies are deleted) and from the transcript too.

use zaun_bot::messages;

use crate::model::Relay;
use crate::{Tickets, store};

pub fn handle(bot: &mut Tickets, message_id: &str) {
    for t in bot.open.values_mut() {
        let copies: Vec<Relay> = t
            .relays
            .iter()
            .filter(|r| r.source == message_id)
            .cloned()
            .collect();
        let forgot = t.forget(message_id);
        if copies.is_empty() && !forgot {
            continue;
        }
        for r in &copies {
            let _ = messages::delete(&r.channel, &r.copy);
        }
        t.relays.retain(|r| r.source != message_id);
        t.staff_messages
            .retain(|m| copies.iter().all(|r| &r.copy != m));
        store::save_ticket(t);
    }
}
