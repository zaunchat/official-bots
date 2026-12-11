//! A role's button on a menu (`r:<menu>:<role id>`): gives or takes that role, as the menu's
//! mode says, and tells only the member what changed.

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;

use crate::SelfRoles;
use crate::model::Action;

/// The button's name, before the first `:` of its `custom_id`.
pub const NAME: &str = "r";

/// The `custom_id` of role `role_id`'s button on menu `menu`.
#[must_use]
pub fn custom_id(menu: u32, role_id: &str) -> String {
    format!("{NAME}:{menu}:{role_id}")
}

/// The menu number and role id after the name.
#[must_use]
pub fn parse(mut args: Args<'_>) -> Option<(u32, &str)> {
    let menu = args.next()?.parse().ok()?;
    let role = args.rest().filter(|r| !r.is_empty())?;
    Some((menu, role))
}

pub fn run(
    bot: &mut SelfRoles,
    _: &Context,
    click: &ComponentInteraction,
    args: Args<'_>,
) -> Result {
    let Some((menu, role)) = parse(args) else {
        return Ok(());
    };
    super::apply(bot, click, menu, &Action::Press(role.to_owned()))
}
