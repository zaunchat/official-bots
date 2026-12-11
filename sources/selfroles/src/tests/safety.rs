//! Roles a menu must never hand out: `@everyone`, bots' roles, roles at or above the bot's,
//! and roles with dangerous permissions unless the community owner allowed them.

use super::*;

fn moderator() -> Member {
    member("MODERATOR", &[])
}

fn add(w: &mut World, role: &'static str, list: Vec<Role>) -> String {
    w.with_roles(list);
    let calls = w.command(
        moderator(),
        "menu add",
        vec![O::I("menu", 1), O::Role("role", role)],
    );
    answer(&calls)
}

fn world() -> World {
    let mut w = World::new();
    w.command(moderator(), "menu create", vec![O::S("title", "Roles")]);
    w
}

#[test]
fn everyone_bots_and_roles_above_the_bot_are_refused() {
    let mut w = world();
    let a = add(&mut w, zaun_bot::permissions::EVERYONE_ROLE_ID, roles());
    assert!(a.contains("everyone has @everyone already"), "{a}");
    let a = add(&mut w, "OTHER", roles());
    assert!(a.contains("**Music** belongs to a bot"), "{a}");
    let a = add(&mut w, "ME", roles());
    assert!(a.contains("belongs to a bot"), "{a}");
    let a = add(&mut w, "HIGH", roles());
    assert!(a.contains("**Admins** is not below my own role"), "{a}");
    assert!(w.db().load(1).unwrap().roles.is_empty());
}

#[test]
fn without_its_own_role_the_bot_refuses() {
    let mut w = world();
    let list: Vec<Role> = roles().into_iter().filter(|r| r.role_id != "ME").collect();
    let a = add(&mut w, "BLUE", list);
    assert!(a.contains("can't find my own role"), "{a}");
}

#[test]
fn dangerous_roles_need_the_owner() {
    let mut w = world();
    let a = add(&mut w, "MOD", roles());
    assert!(a.contains("**Mods** can"), "{a}");
    assert!(a.contains("/roles allow-dangerous"), "{a}");

    // A moderator who is not the owner cannot allow it.
    w.owner_is(OWNER);
    let calls = w.command(moderator(), "allow-dangerous", vec![O::Role("role", "MOD")]);
    assert!(
        answer(&calls).contains("Only the community owner"),
        "{}",
        answer(&calls)
    );
    assert!(w.db().allowed().is_empty());

    // The owner can.
    w.owner_is(OWNER);
    let calls = w.command(
        member(OWNER, &[]),
        "allow-dangerous",
        vec![O::Role("role", "MOD")],
    );
    assert!(
        answer(&calls).contains("Menus may now hand out <@&MOD>"),
        "{}",
        answer(&calls)
    );
    assert_eq!(w.db().allowed(), ["MOD"]);
    let a = add(&mut w, "MOD", roles());
    assert!(
        a.starts_with("Added **Mods**") || a.contains("Added **Mods**"),
        "{a}"
    );
    let calls = w.press(member("ADA", &[]), 1, "MOD");
    assert_eq!(role_changes(&calls).0, ["MOD"]);

    // Taken back: the next press is refused, and the menu still lists it.
    w.owner_is(OWNER);
    w.command(
        member(OWNER, &[]),
        "disallow-dangerous",
        vec![O::Role("role", "MOD")],
    );
    assert!(w.db().allowed().is_empty());
    let calls = w.press(member("BO", &[]), 1, "MOD");
    assert!(
        answer(&calls).contains("I can't give you that role: **Mods** can"),
        "{}",
        answer(&calls)
    );
    assert_eq!(role_changes(&calls), (vec![], vec![]));
}

#[test]
fn a_role_changed_after_it_was_added_is_checked_at_the_press() {
    let mut w = world();
    add(&mut w, "BLUE", roles());
    // Blue gains Administrator; then it moves above the bot.
    let mut list = roles();
    for r in &mut list {
        if r.role_id == "BLUE" {
            r.permissions = Permissions::ADMINISTRATOR.bits();
        }
    }
    w.with_roles(list);
    let calls = w.component(member("ADA", &[]), "r:1:BLUE", 2, &[]);
    assert!(
        answer(&calls).contains("can't give you that role"),
        "{}",
        answer(&calls)
    );
    assert!(named(&calls, "community.add_role").is_empty());

    let mut list = roles();
    for r in &mut list {
        if r.role_id == "BLUE" {
            r.position = 11;
        }
    }
    w.with_roles(list);
    let calls = w.component(member("ADA", &[]), "r:1:BLUE", 2, &[]);
    assert!(
        answer(&calls).contains("not below my own role"),
        "{}",
        answer(&calls)
    );
    // Taking it away stays possible (the host decides).
    let mut list = roles();
    for r in &mut list {
        if r.role_id == "BLUE" {
            r.position = 11;
        }
    }
    w.with_roles(list);
    let calls = w.component(member("ADA", &["BLUE"]), "r:1:BLUE", 2, &[]);
    assert_eq!(role_changes(&calls).1, ["BLUE"]);
}
