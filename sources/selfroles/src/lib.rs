//! Self-roles: role menus members pick their own roles from. Whoever can manage roles posts a
//! menu with `/roles menu create` and puts roles on it with `/roles menu add`; members press a
//! role's button or pick in its select, and only they read what changed ("Added Blue, removed
//! Red."). A menu lets members pick any number, one at a time, only add or only remove, may
//! need a role and may cap how many of its roles one member holds.
//!
//! The bot never hands out `@everyone`, a bot's role, a role at or above its own, or a role
//! with permissions to manage the community or its members, unless the community owner
//! allowed that role. Menus are kept in storage, so their buttons work after restarts, and a
//! deleted role comes off every menu.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state, its [`EventHandler`] impl (role events) and its
//!   [`Framework`] impl, whose router (`commands::router`) hands each command, suggestion,
//!   button and select to its handler.
//! - `commands/`: `/roles`, one file per sub-command, and the router.
//! - `components/`: a role's button and a menu's select.
//! - `events/`: a role deleted or changed.
//! - `model.rs`, `safety.rs`: a menu and what a press or pick changes, and which roles may be
//!   handed out, with no host calls, so they are tested natively.
//! - `menus.rs`: the host calls around a menu (post, edit, delete, roles, owner).
//! - `render.rs`, `text.rs`: the menu message and the answers.
//! - `store.rs`: what the bot keeps in storage.

mod commands;
mod components;
mod events;
mod menus;
pub mod model;
mod render;
pub mod safety;
mod store;
mod text;

#[cfg(test)]
mod tests;

use zaun_bot::framework::{App, Framework, Router};
use zaun_bot::prelude::*;

/// The bot's state: only its storage. Everything about the menus lives there.
#[derive(Default)]
pub(crate) struct SelfRoles {
    pub db: store::Db,
}

impl EventHandler for SelfRoles {
    fn role_delete(&mut self, _: &Context, role_id: Id) -> Result {
        events::role_deleted::handle(self, &role_id);
        Ok(())
    }

    fn role_update(&mut self, _: &Context, role: Role) -> Result {
        events::role_updated::handle(self, &role);
        Ok(())
    }
}

impl Framework for SelfRoles {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<SelfRoles>);
