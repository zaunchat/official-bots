//! The **Close** button (`close:<number>`), on a ticket's card in the staff channel and on
//! the first direct message of the ticket. The staff close any ticket with it; a member
//! closes only a ticket they are in.

use zaun_bot::prelude::*;

use crate::model::tag;
use crate::{Tickets, tickets};

pub const PREFIX: &str = "close";

/// The button's `custom_id` for ticket `number`.
pub fn id(number: u32) -> String {
    format!("{PREFIX}:{number}")
}

pub fn run(bot: &mut Tickets, ctx: &Context, number: u32) {
    if bot.is_staff_channel(&ctx.channel_id) {
        tickets::close(bot, ctx, number, None, true);
        return;
    }
    let mine = bot
        .open
        .get(&number)
        .is_some_and(|t| t.has_member(&ctx.member.member_id));
    if mine {
        tickets::close(bot, ctx, number, None, false);
    } else {
        let _ = ctx.reply_ephemeral(format!("Ticket {} is already closed.", tag(number)));
    }
}
