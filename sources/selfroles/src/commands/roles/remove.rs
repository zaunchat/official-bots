//! `/roles menu remove menu role`: takes a role off a menu. Members who have it keep it.

use zaun_bot::prelude::*;

use crate::{SelfRoles, menus};

pub fn run(bot: &mut SelfRoles, _: &Context, command: &CommandInteraction) -> Result {
    let mut menu = super::menu_of(bot, command)?;
    let role_id = command.option("role").id()?.to_owned();
    let name = menu.shown(&role_id);
    if !menu.has(&role_id) {
        return Err(format!("That role is not on menu #{}.", menu.id).into());
    }
    menu.roles.retain(|e| e.role_id != role_id);
    let refresh = menus::refresh(&bot.db, &mut menu);
    super::tell(
        command,
        format!(
            "Took **{name}** off menu #{}. Members who have it keep it.{}",
            menu.id,
            menus::after(&refresh)
        ),
    )
}
