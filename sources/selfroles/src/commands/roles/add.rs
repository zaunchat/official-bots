//! `/roles menu add menu role [label] [emoji] [description]`: puts a role on a menu (or
//! changes its label, emoji or description when it is there already), after checking the bot
//! may hand it out: below the bot's own role, not a bot's, not `@everyone`, and without
//! dangerous permissions unless the owner allowed it.

use zaun_bot::prelude::*;

use crate::model::{self, Entry};
use crate::{SelfRoles, menus};

pub fn run(bot: &mut SelfRoles, _: &Context, command: &CommandInteraction) -> Result {
    let mut menu = super::menu_of(bot, command)?;
    let role_id = command.option("role").id()?.to_owned();
    let roles = menus::roles()?;
    let role = roles
        .iter()
        .find(|r| r.role_id == role_id)
        .or_else(|| command.option("role").role().ok())
        .ok_or("That role no longer exists.")?;
    menus::may_hand_out(&bot.db, &roles, role, &command.context().bot_id)
        .map_err(|why| format!("I can't put that role on a menu: {why}."))?;

    let label = command
        .get::<String>("label")
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty());
    let emoji = match command.get::<String>("emoji") {
        Some(e) => Some(model::emoji(&e).map_err(|why| format!("I can't use that: {why}."))?),
        None => None,
    };
    let description = command
        .get::<String>("description")
        .map(|d| d.trim().to_owned())
        .filter(|d| !d.is_empty());

    let changed = if let Some(entry) = menu.roles.iter_mut().find(|e| e.role_id == role_id) {
        entry.name.clone_from(&role.name);
        if label.is_some() {
            entry.label = label;
        }
        if emoji.is_some() {
            entry.emoji = emoji;
        }
        if description.is_some() {
            entry.description = description;
        }
        "Updated"
    } else {
        let room = menu.style.capacity();
        if menu.roles.len() >= room {
            return Err(format!(
                "Menu #{} holds {room} roles already, the most it can show. Start another \
                 menu, or take a role off.",
                menu.id
            )
            .into());
        }
        menu.roles.push(Entry {
            role_id: role_id.clone(),
            name: role.name.clone(),
            label,
            emoji,
            description,
        });
        "Added"
    };
    let refresh = menus::refresh(&bot.db, &mut menu);
    super::tell(
        command,
        format!(
            "{changed} **{}** on menu #{}.{}",
            menu.shown(&role_id),
            menu.id,
            menus::after(&refresh)
        ),
    )
}
