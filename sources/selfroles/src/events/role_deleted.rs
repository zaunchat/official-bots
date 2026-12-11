//! A role was deleted: it comes off every menu that had it (as a role to pick, or as the role
//! a menu needs), and those menus' messages are edited.

use crate::{SelfRoles, menus};

pub fn handle(bot: &SelfRoles, role_id: &str) {
    for mut menu in bot.db.all() {
        if menu.forget_role(role_id) {
            menus::refresh(&bot.db, &mut menu);
        }
    }
    let mut allowed = bot.db.allowed();
    if allowed.iter().any(|r| r == role_id) {
        allowed.retain(|r| r != role_id);
        let _ = bot.db.set_allowed(&allowed);
    }
}
