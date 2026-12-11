//! Role events: a deleted role comes off menus, a renamed one is shown by its new name, and
//! the same event twice changes nothing the second time.

use super::*;
use crate::events::{role_deleted, role_updated};

#[test]
fn a_deleted_role_comes_off_every_menu_once() {
    let mut w = World::new();
    w.colors("multiple");
    w.command(
        member("MODERATOR", &[]),
        "menu edit",
        vec![O::I("menu", 1), O::Role("required-role", "VIP")],
    );
    w.db().set_allowed(&["RED".to_owned()]).unwrap();
    let _ = testing::calls();
    role_deleted::handle(&w.app.state, "RED");
    let calls = testing::calls();
    assert_eq!(named(&calls, "messages.edit").len(), 1);
    assert!(!named(&calls, "messages.edit")[0].args[2].contains("r:1:RED"));
    assert!(!w.db().load(1).unwrap().has("RED"));
    assert!(w.db().allowed().is_empty());
    // Again (a replay): nothing to do.
    role_deleted::handle(&w.app.state, "RED");
    assert!(testing::calls().is_empty());
    // The required role going away opens the menu to everyone.
    role_deleted::handle(&w.app.state, "VIP");
    assert!(w.db().load(1).unwrap().required_role.is_none());
}

#[test]
fn a_renamed_role_is_shown_by_its_new_name() {
    let mut w = World::new();
    w.colors("multiple");
    let _ = testing::calls();
    let renamed = role("BLUE", "Azure", 2, Permissions::NONE, None);
    role_updated::handle(&w.app.state, &renamed);
    let calls = testing::calls();
    assert_eq!(named(&calls, "messages.edit").len(), 1);
    assert!(named(&calls, "messages.edit")[0].args[2].contains("Azure"));
    role_updated::handle(&w.app.state, &renamed);
    assert!(
        testing::calls().is_empty(),
        "the same update twice edits once"
    );
    // A label of the menu's own hides the rename: stored, not redrawn.
    let mut m = w.db().load(1).unwrap();
    m.roles[1].label = Some("Team red".to_owned());
    w.db().save(&m).unwrap();
    role_updated::handle(
        &w.app.state,
        &role("RED", "Crimson", 3, Permissions::NONE, None),
    );
    assert!(named(&testing::calls(), "messages.edit").is_empty());
    assert_eq!(w.db().load(1).unwrap().roles[1].name, "Crimson");
    // Unrelated roles change nothing.
    role_updated::handle(
        &w.app.state,
        &role("ZZZ", "Other", 3, Permissions::NONE, None),
    );
    assert!(testing::calls().is_empty());
}
