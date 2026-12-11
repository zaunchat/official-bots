//! The menu message's buttons and select. Each file handles one kind, named by what its
//! `custom_id` starts with: `r:` is a role's button (`r:<menu>:<role id>`), `s:` the select
//! (`s:<menu>`). The router (`commands::router`) hands each to its file by the name before the
//! first `:`. Both end in [`apply`]: what the member did, checked against the menu's rules and
//! each role's safety, then the roles given and taken and an answer only they see.

pub mod pick;
pub mod press;

use zaun_bot::prelude::*;

use crate::model::{Action, Refusal, plan};
use crate::{SelfRoles, menus, text};

/// Applies `action` on menu `id` for whoever clicked.
pub fn apply(bot: &SelfRoles, click: &ComponentInteraction, id: u32, action: &Action) -> Result {
    let mut menu = bot
        .db
        .load(id)
        .ok_or("This role menu was deleted. Ask a moderator for the new one.")?;
    let roles = menus::roles().map_err(|e| {
        Error::from(e)
            .with_message("I couldn't read the community's roles just now. Try again in a moment.")
    })?;

    // Roles deleted since the menu was last shown come off it first.
    let gone: Vec<String> = menu
        .roles
        .iter()
        .filter(|e| !roles.iter().any(|r| r.role_id == e.role_id))
        .map(|e| e.role_id.clone())
        .collect();
    if !gone.is_empty() {
        for role in &gone {
            menu.forget_role(role);
        }
        menus::refresh(&bot.db, &mut menu);
        let touched = match action {
            Action::Press(r) => gone.contains(r),
            Action::Pick(p) => p.iter().any(|r| gone.contains(r)),
        };
        if touched {
            return Err("That role no longer exists, so I took it off the menu.".into());
        }
    }

    let held = &click.member().role_ids;
    let change = plan(&menu, held, action).map_err(|r| match r {
        Refusal::NeedsRole(role) => format!(
            "This menu is only for members with {}.",
            zaun_bot::mention::role(&role)
        ),
        Refusal::TooMany(max) => {
            format!("You can hold at most {max} roles from this menu. Give one up first.")
        }
        Refusal::NotOnMenu(_) => "That role is no longer on this menu.".to_owned(),
    })?;

    // Every role given is checked as it is now: one made dangerous, or moved above the bot,
    // since it was added is refused.
    for add in &change.add {
        let role = roles
            .iter()
            .find(|r| &r.role_id == add)
            .ok_or("That role no longer exists.")?;
        menus::may_hand_out(&bot.db, &roles, role, &click.context().bot_id)
            .map_err(|why| format!("I can't give you that role: {why}."))?;
    }

    let member = click.member();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut problems = Vec::new();
    for role in &change.remove {
        let name = menu.shown(role);
        match member.roles().remove(role) {
            Ok(()) => removed.push(name),
            Err(e) => problems.push(text::refused("take away", &name, &e)),
        }
    }
    for role in &change.add {
        let name = menu.shown(role);
        match member.roles().add(role) {
            Ok(()) => added.push(name),
            Err(e) => problems.push(text::refused("give you", &name, &e)),
        }
    }
    let mut answer = if problems.is_empty() || !(added.is_empty() && removed.is_empty()) {
        text::summary(&added, &removed)
    } else {
        String::new()
    };
    for p in problems {
        if !answer.is_empty() {
            answer.push('\n');
        }
        answer.push_str(&p);
    }
    click.reply(CreateReply::from(answer).ephemeral(true))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zaun_bot::custom_id;

    #[test]
    fn custom_ids_read_back() {
        assert_eq!(press::custom_id(3, "ROLE"), "r:3:ROLE");
        assert_eq!(pick::custom_id(12), "s:12");
        let (name, args) = custom_id::split("r:3:ROLE");
        assert_eq!(name, press::NAME);
        assert_eq!(press::parse(args), Some((3, "ROLE")));
        let (name, args) = custom_id::split("s:12");
        assert_eq!(name, pick::NAME);
        assert_eq!(pick::parse(args), Some(12));
        assert_eq!(press::parse(custom_id::split("r:x:ROLE").1), None);
        assert_eq!(press::parse(custom_id::split("r:3").1), None);
        assert_eq!(pick::parse(custom_id::split("s:").1), None);
    }
}
