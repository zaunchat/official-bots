//! A role changed: menus that show its name (without a label of their own) show the new one.
//! A role that became dangerous, or moved above the bot, is refused when someone picks it.

use zaun_bot::types::Role;

use crate::{SelfRoles, menus};

pub fn handle(bot: &SelfRoles, role: &Role) {
    for mut menu in bot.db.all() {
        let mut shown_changed = false;
        let mut stored_changed = false;
        for e in menu.roles.iter_mut().filter(|e| e.role_id == role.role_id) {
            if e.name != role.name {
                e.name.clone_from(&role.name);
                stored_changed = true;
                shown_changed |= e.label.is_none();
            }
        }
        if shown_changed {
            menus::refresh(&bot.db, &mut menu);
        } else if stored_changed {
            let _ = bot.db.save(&menu);
        }
    }
}
