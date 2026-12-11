//! `/roles menu delete menu`: deletes a menu and its message. Members keep the roles they
//! picked.

use zaun_bot::prelude::*;

use crate::{SelfRoles, menus};

pub fn run(bot: &mut SelfRoles, _: &Context, command: &CommandInteraction) -> Result {
    let menu = super::menu_of(bot, command)?;
    menus::unpost(&menu);
    bot.db.delete(menu.id);
    super::tell(
        command,
        format!(
            "Deleted role menu #{} ({}). Members keep the roles they picked.",
            menu.id, menu.title
        ),
    )
}
