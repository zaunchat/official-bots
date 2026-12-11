//! `/roles menu list`: every role menu, with its number, roles, mode and where it is.

use zaun_bot::prelude::*;
use zaun_bot::text::truncate;

use crate::{SelfRoles, render};

pub fn run(bot: &mut SelfRoles, _: &Context, command: &CommandInteraction) -> Result {
    let menus = bot.db.all();
    if menus.is_empty() {
        return super::tell(
            command,
            "No role menus yet: start one with `/roles menu create`.",
        );
    }
    let lines: Vec<String> = menus.iter().map(render::line).collect();
    let mut text = format!("**Role menus**\n{}", lines.join("\n"));
    let allowed = bot.db.allowed();
    if !allowed.is_empty() {
        let roles: Vec<String> = allowed.iter().map(|r| zaun_bot::mention::role(r)).collect();
        text.push_str(&format!(
            "\n\nThe owner lets menus hand out these powerful roles: {}",
            roles.join(", ")
        ));
    }
    super::tell(command, truncate(&text, 2000))
}
