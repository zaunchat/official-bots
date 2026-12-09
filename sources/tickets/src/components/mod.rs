//! The buttons and the form. Each file holds one kind, named by its `custom_id`: the panel's
//! **Open a ticket** button and the form it shows (`open`), and the ticket's **Claim**
//! (`claim:<number>`) and **Close** (`close:<number>`) buttons.

pub mod claim;
pub mod close;
pub mod open;

use zaun_bot::prelude::*;

use crate::Tickets;

/// Runs the button a member pressed.
pub fn run(bot: &mut Tickets, ctx: &Context, component: &ComponentData) {
    let id = component.custom_id.as_str();
    if id == open::BUTTON {
        open::show_form(bot, ctx);
        return;
    }
    let Some((prefix, n)) = id.split_once(':') else {
        return;
    };
    let Ok(number) = n.parse::<u32>() else { return };
    match prefix {
        claim::PREFIX => claim::run(bot, ctx, number),
        close::PREFIX => close::run(bot, ctx, number),
        _ => {}
    }
}

/// Runs the form a member sent.
pub fn submit(bot: &mut Tickets, ctx: &Context, form: &ModalData) {
    if form.custom_id == open::FORM {
        open::submit(bot, ctx, form);
    }
}
