//! A panel's button (`tk-open:<type>`) and the form it shows (`tk-form:<type>`): the member
//! says what they need, and the ticket's channel is made.

use zaun_bot::prelude::*;

use super::ids;
use crate::model::{self, Status};
use crate::{Tickets, text, tickets};

/// The button: shows the form, unless tickets aren't set up or the member already has as
/// many open tickets of this type as they may.
pub fn show_form(bot: &Tickets, ctx: &Context, kind: &str) {
    let Some(t) = bot.settings.kind(kind) else {
        let _ = ctx.reply_ephemeral(
            "Tickets aren't set up yet (or this panel is out of date): ask the staff.",
        );
        return;
    };
    let me = &ctx.member.member_id;
    if model::open_count(bot.tickets.values(), me, kind) >= usize::from(bot.settings.limit) {
        let yours: Vec<String> = bot
            .tickets
            .values()
            .filter(|x| x.opener == *me && x.kind == kind && x.status == Status::Open)
            .map(|x| text::channel(&x.channel))
            .collect();
        let _ = ctx.reply_ephemeral(format!(
            "You already have an open {} ticket: {}.",
            t.name,
            yours.join(", ")
        ));
        return;
    }
    let modal = Modal::new(
        ids::form(kind),
        text::cut(&format!("Open a ticket: {}", t.name), 45),
    )
    .input(
        "What do you need help with?",
        TextInput::paragraph("reason")
            .length(5, 1000)
            .placeholder("The staff read this first"),
    );
    let _ = ctx.show_modal(modal);
}

/// The form was sent: the ticket opens (its limit is checked again).
pub fn submit(bot: &mut Tickets, ctx: &Context, kind: &str, form: &ModalData) {
    let reason = form.text("reason").unwrap_or_default().trim().to_owned();
    if reason.is_empty() {
        let _ = ctx.reply_ephemeral("Say what you need help with.");
        return;
    }
    // Making a channel takes a few seconds: the member sees "thinking" meanwhile.
    let _ = ctx.defer(true);
    tickets::open(bot, ctx, kind, reason);
}
