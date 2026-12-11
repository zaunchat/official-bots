//! `/roles allow-dangerous role` and `/roles disallow-dangerous role`, for the community owner
//! alone: whether menus may hand out a role whose permissions let its holders manage the
//! community or its members (see `safety::DANGEROUS`). Everything else about a role is still
//! checked: it stays below the bot's own role.

use zaun_bot::mention;
use zaun_bot::prelude::*;

use crate::{SelfRoles, menus};

/// Only the owner goes on.
fn owner_only(command: &CommandInteraction) -> Result {
    let owner = menus::is_owner(&command.member().member_id).map_err(|e| {
        Error::from(e)
            .with_message("I couldn't check who owns this community. Try again in a moment.")
    })?;
    if owner {
        Ok(())
    } else {
        Err("Only the community owner can decide which powerful roles menus may hand out.".into())
    }
}

pub fn allow(bot: &mut SelfRoles, _: &Context, command: &CommandInteraction) -> Result {
    owner_only(command)?;
    let role = command.option("role").id()?.to_owned();
    let mut allowed = bot.db.allowed();
    if !allowed.contains(&role) {
        allowed.push(role.clone());
        bot.db.set_allowed(&allowed)?;
    }
    super::tell(
        command,
        format!(
            "Menus may now hand out {} despite its permissions. Whoever picks it gets them: \
             `/roles disallow-dangerous` takes this back.",
            mention::role(&role)
        ),
    )
}

pub fn disallow(bot: &mut SelfRoles, _: &Context, command: &CommandInteraction) -> Result {
    owner_only(command)?;
    let role = command.option("role").id()?.to_owned();
    let mut allowed = bot.db.allowed();
    allowed.retain(|r| *r != role);
    bot.db.set_allowed(&allowed)?;
    super::tell(
        command,
        format!(
            "Menus no longer hand out {} while it has powerful permissions.",
            mention::role(&role)
        ),
    )
}
