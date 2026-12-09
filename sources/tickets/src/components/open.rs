//! The panel's **Open a ticket** button (`open`) and the form it shows (`open-form`): the
//! member picks a category (when there are some) and says what they need help with, and the
//! ticket opens in their direct messages with the bot.

use zaun_bot::prelude::*;

use crate::{Tickets, tickets};

/// The panel's button.
pub const BUTTON: &str = "open";
/// The form it shows.
pub const FORM: &str = "open-form";

/// The button: shows the form, unless tickets aren't set up or the member has as many open
/// tickets as they may.
pub fn show_form(bot: &Tickets, ctx: &Context) {
    if bot.settings.staff_channel.is_none() {
        let _ = ctx
            .reply_ephemeral("Tickets aren't set up yet: the staff need to pick a staff channel.");
        return;
    }
    let mine = bot.opened_by(&ctx.member.member_id);
    if mine >= usize::from(bot.settings.limit) {
        let _ = ctx.reply_ephemeral(format!(
            "You already have {mine} open ticket{}. Write in your direct messages with me, or \
             close it with `/ticket close` first.",
            if mine == 1 { "" } else { "s" }
        ));
        return;
    }
    let mut modal = Modal::new(FORM, "Open a ticket");
    if !bot.settings.categories.is_empty() {
        let options: Vec<(&str, &str)> = bot
            .settings
            .categories
            .iter()
            .map(|c| (c.as_str(), c.as_str()))
            .collect();
        modal = modal.select("Category", Select::strings("category", &options));
    }
    modal = modal.input(
        "What do you need help with?",
        TextInput::paragraph("reason")
            .length(5, 1000)
            .placeholder("The staff read this first"),
    );
    let _ = ctx.show_modal(modal);
}

/// The form was sent: checks it again (things may have changed while it was open), then opens
/// the ticket.
pub fn submit(bot: &mut Tickets, ctx: &Context, form: &ModalData) {
    let Some(staff) = bot.settings.staff_channel.clone() else {
        let _ = ctx.reply_ephemeral("Tickets aren't set up yet.");
        return;
    };
    if bot.opened_by(&ctx.member.member_id) >= usize::from(bot.settings.limit) {
        let _ = ctx.reply_ephemeral("You already have an open ticket.");
        return;
    }
    let reason = form.text("reason").unwrap_or_default().trim().to_owned();
    if reason.is_empty() {
        let _ = ctx.reply_ephemeral("Say what you need help with.");
        return;
    }
    let category = form
        .components
        .iter()
        .find(|c| c.custom_id == "category")
        .and_then(|c| c.values.first().cloned().or_else(|| c.value.clone()))
        .filter(|c| bot.settings.categories.contains(c));
    tickets::open(bot, ctx, staff, category, reason);
}
