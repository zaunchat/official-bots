//! `/roles menu repost menu [channel]`: posts a menu again (where it was, or in the channel
//! picked) and deletes its old message: for a message someone deleted, or to move a menu.

use zaun_bot::mention;
use zaun_bot::prelude::*;

use crate::{SelfRoles, menus};

pub fn run(bot: &mut SelfRoles, _: &Context, command: &CommandInteraction) -> Result {
    let mut menu = super::menu_of(bot, command)?;
    let channel = command
        .get::<String>("channel")
        .unwrap_or_else(|| menu.channel.clone());
    let old = menu.clone();
    menu.channel.clone_from(&channel);
    menus::post(&bot.db, &mut menu).map_err(|e| {
        let code = e.code.clone();
        Error::from(e).with_message(format!(
            "I couldn't post the menu in {} ({code}): check that I can see that channel, send \
             messages and embed links in it.",
            mention::channel(&channel)
        ))
    })?;
    menus::unpost(&old);
    super::tell(
        command,
        format!(
            "Role menu #{} is up in {}.",
            menu.id,
            mention::channel(&channel)
        ),
    )
}
