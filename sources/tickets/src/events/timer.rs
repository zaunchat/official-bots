//! A timer fired: `delete:<number>` deletes that ticket's channel, a few seconds after the
//! staff pressed Delete (`tickets::delete`).

use crate::{Tickets, tickets};

pub fn handle(bot: &mut Tickets, tag: &str) {
    if let Some(n) = tag
        .strip_prefix(tickets::DELETE_TAG)
        .and_then(|n| n.parse::<u32>().ok())
    {
        tickets::finish_delete(bot, n);
    }
}
