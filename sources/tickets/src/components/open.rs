//! A panel's button (`tk-open:<type>`) and the form it shows (`tk-form:<type>`): the member
//! says what they need, and the ticket's channel is made. 1.0's panels have `open`, which
//! opens the first type.

use zaun_bot::InteractionContext;
use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;
use zaun_bot::text::truncate;

use super::ids;
use crate::model::{self, Status};
use crate::{Tickets, tickets};

/// A panel's button, `tk-open:<type>`.
pub fn pressed(bot: &mut Tickets, _: &Context, c: &ComponentInteraction, mut a: Args) -> Result {
    a.rest()
        .map_or(Ok(()), |kind| show_form(bot, c.context(), kind))
}

/// 1.0's panel button, `open`: the first type.
pub fn pressed_old(bot: &mut Tickets, _: &Context, c: &ComponentInteraction, a: Args) -> Result {
    if !a.is_empty() {
        return Ok(());
    }
    let first = bot.settings.types.first().map(|t| t.key.clone());
    show_form(bot, c.context(), first.as_deref().unwrap_or_default())
}

/// Shows the form, unless tickets aren't set up or the member already has as many open
/// tickets of this type as they may.
pub fn show_form(bot: &Tickets, ctx: &InteractionContext, kind: &str) -> Result {
    let t = bot
        .settings
        .kind(kind)
        .ok_or("Tickets aren't set up yet (or this panel is out of date): ask the staff.")?;
    let me = &ctx.member.member_id;
    if model::open_count(bot.tickets.values(), me, kind) >= usize::from(bot.settings.limit) {
        let yours: Vec<String> = bot
            .tickets
            .values()
            .filter(|x| x.opener == *me && x.kind == kind && x.status == Status::Open)
            .map(|x| mention::channel(&x.channel))
            .collect();
        return Err(format!(
            "You already have an open {} ticket: {}.",
            t.name,
            yours.join(", ")
        )
        .into());
    }
    let modal = CreateModal::new(
        ids::form(kind),
        truncate(&format!("Open a ticket: {}", t.name), 45),
    )
    .input(
        "What do you need help with?",
        CreateInputText::paragraph("reason")
            .length(5, 1000)
            .placeholder("The staff read this first"),
    );
    let _ = ctx.show_modal(modal);
    Ok(())
}

/// The form `tk-form:<type>` was sent: the ticket opens (its limit is checked again).
pub fn submit(bot: &mut Tickets, _: &Context, form: &ModalInteraction, mut a: Args) -> Result {
    let Some(kind) = a.rest() else {
        return Ok(());
    };
    let reason = form.value("reason").unwrap_or_default().trim().to_owned();
    if reason.is_empty() {
        return Err("Say what you need help with.".into());
    }
    // Making a channel takes a few seconds: the member sees "thinking" meanwhile.
    let _ = form.defer_ephemeral();
    tickets::open(bot, form.context(), kind, reason);
    Ok(())
}
