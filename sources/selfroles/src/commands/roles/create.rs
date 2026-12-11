//! `/roles menu create title [description] [mode] [style] [required-role] [max] [channel]`:
//! posts a new, empty role menu here or in the channel picked. Roles go on it with
//! `/roles menu add`.

use zaun_bot::mention;
use zaun_bot::permissions::EVERYONE_ROLE_ID;
use zaun_bot::prelude::*;

use crate::model::{self, MAX_DESCRIPTION, MAX_MENUS, Menu, Mode, Style};
use crate::{SelfRoles, menus};

pub fn run(bot: &mut SelfRoles, _: &Context, command: &CommandInteraction) -> Result {
    let title = model::title(command.option("title").string().unwrap_or_default())
        .map_err(|why| format!("I can't make that menu: {why}."))?;
    let description = command
        .get::<String>("description")
        .map(|d| d.trim().chars().take(MAX_DESCRIPTION).collect::<String>())
        .filter(|d| !d.is_empty());
    let mode = command
        .get::<String>("mode")
        .and_then(|m| Mode::parse(&m))
        .unwrap_or_default();
    let style = command
        .get::<String>("style")
        .and_then(|s| Style::parse(&s))
        .unwrap_or_default();
    let required_role = command
        .get::<String>("required-role")
        .filter(|r| r != EVERYONE_ROLE_ID);
    let max = command.get::<u8>("max").filter(|m| *m > 0);
    let channel = command
        .get::<String>("channel")
        .unwrap_or_else(|| command.channel_id().to_owned());

    let count = bot.db.all().len();
    if count >= MAX_MENUS {
        return Err(format!(
            "This community has {MAX_MENUS} role menus, the most I keep. Delete one first \
             (`/roles menu list`)."
        )
        .into());
    }
    let id = bot.db.next_id().map_err(|e| {
        Error::from(e)
            .with_message("I can't save a new menu right now (my storage is full or not granted).")
    })?;
    let mut menu = Menu {
        id,
        title,
        description,
        mode,
        style,
        required_role,
        max,
        channel: channel.clone(),
        message: None,
        roles: Vec::new(),
    };
    menus::post(&bot.db, &mut menu).map_err(|e| {
        let code = e.code.clone();
        Error::from(e).with_message(format!(
            "I couldn't post the menu in {} ({code}): check that I can see that channel, send \
             messages and embed links in it.",
            mention::channel(&channel)
        ))
    })?;
    super::tell(
        command,
        format!(
            "Role menu #{id} is up in {}. Add roles with `/roles menu add menu: {id} role: …`.",
            mention::channel(&channel)
        ),
    )
}
