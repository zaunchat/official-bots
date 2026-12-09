//! The buttons and menus on the bot's messages. Each file holds one kind, named by its
//! `custom_id`; `run` picks the one a member used.

pub mod cancel;

use zaun_bot::prelude::*;

use crate::Reminders;

/// Runs the component a member used.
pub fn run(bot: &mut Reminders, ctx: &Context, component: &ComponentData) {
    if component.custom_id == cancel::ID {
        cancel::run(bot, ctx, component);
    }
}
