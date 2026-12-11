//! `/roles menu edit menu [title] [description] [mode] [style] [required-role] [max] [clear]`:
//! changes a menu's text or rules, and its message with them. `clear` takes the description,
//! the required role or the maximum off.

use zaun_bot::permissions::EVERYONE_ROLE_ID;
use zaun_bot::prelude::*;

use crate::model::{self, MAX_DESCRIPTION, Mode, Style};
use crate::{SelfRoles, menus};

pub fn run(bot: &mut SelfRoles, _: &Context, command: &CommandInteraction) -> Result {
    let mut menu = super::menu_of(bot, command)?;
    let before = menu.clone();
    if let Some(t) = command.get::<String>("title") {
        menu.title = model::title(&t).map_err(|why| format!("I can't use that title: {why}."))?;
    }
    if let Some(d) = command.get::<String>("description") {
        let d: String = d.trim().chars().take(MAX_DESCRIPTION).collect();
        menu.description = (!d.is_empty()).then_some(d);
    }
    if let Some(m) = command.get::<String>("mode").and_then(|m| Mode::parse(&m)) {
        menu.mode = m;
    }
    if let Some(s) = command
        .get::<String>("style")
        .and_then(|s| Style::parse(&s))
    {
        if menu.roles.len() > s.capacity() {
            return Err(format!(
                "Menu #{} has {} roles; a menu showing {} holds at most {}. Take some off first.",
                menu.id,
                menu.roles.len(),
                s.name(),
                s.capacity()
            )
            .into());
        }
        menu.style = s;
    }
    if let Some(r) = command.get::<String>("required-role") {
        menu.required_role = (r != EVERYONE_ROLE_ID).then_some(r);
    }
    if let Some(m) = command.get::<u8>("max") {
        menu.max = (m > 0).then_some(m);
    }
    match command.get::<String>("clear").as_deref() {
        Some("description") => menu.description = None,
        Some("required-role") => menu.required_role = None,
        Some("max") => menu.max = None,
        _ => {}
    }
    if menu == before {
        return super::tell(command, format!("Menu #{} is unchanged.", menu.id));
    }
    let refresh = menus::refresh(&bot.db, &mut menu);
    super::tell(
        command,
        format!("Menu #{} is updated.{}", menu.id, menus::after(&refresh)),
    )
}
