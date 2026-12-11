//! A menu's select (`s:<menu>`): what the member picked is what they want from this menu, as
//! the menu's mode reads it (see `model::plan`), and only they read what changed.

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;

use crate::SelfRoles;
use crate::model::Action;

/// The select's name, before the `:` of its `custom_id`.
pub const NAME: &str = "s";

/// The `custom_id` of menu `menu`'s select.
#[must_use]
pub fn custom_id(menu: u32) -> String {
    format!("{NAME}:{menu}")
}

/// The menu number after the name.
#[must_use]
pub fn parse(mut args: Args<'_>) -> Option<u32> {
    args.rest()?.parse().ok()
}

pub fn run(
    bot: &mut SelfRoles,
    _: &Context,
    click: &ComponentInteraction,
    args: Args<'_>,
) -> Result {
    let Some(menu) = parse(args) else {
        return Ok(());
    };
    super::apply(bot, click, menu, &Action::Pick(click.values().to_vec()))
}
