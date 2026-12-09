//! The **Claim** button on a ticket's card (`claim:<number>`): the staff member who presses
//! it takes the ticket on. It works only in the staff channel.

use zaun_bot::prelude::*;

use crate::{Tickets, tickets};

pub const PREFIX: &str = "claim";

/// The button's `custom_id` for ticket `number`.
pub fn id(number: u32) -> String {
    format!("{PREFIX}:{number}")
}

pub fn run(bot: &mut Tickets, ctx: &Context, number: u32) {
    if bot.is_staff_channel(&ctx.channel_id) {
        tickets::claim(bot, ctx, number);
    }
}
