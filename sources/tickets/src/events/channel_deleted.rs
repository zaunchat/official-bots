//! A ticket's channel was deleted by hand (or the bot can no longer see it): the ticket is
//! forgotten, so its opener may open another one.

use zaun_bot::log_info;

use crate::{Tickets, store};

pub fn handle(bot: &mut Tickets, channel: &str) {
    let Some(n) = bot.by_channel(channel) else {
        return;
    };
    bot.tickets.remove(&n);
    store::forget_ticket(n, &bot.tickets);
    log_info!("ticket {n}: its channel is gone; forgotten");
}
