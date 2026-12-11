//! The members' side: presses and picks in each mode, the rules a menu sets, the host's
//! refusals in words, and menus that keep working after a restart.

use super::*;

fn ada(roles: &[&str]) -> Member {
    member("ADA", roles)
}

#[test]
fn multiple_buttons_toggle() {
    let mut w = World::new();
    w.colors("multiple");
    let calls = w.press(ada(&[]), 1, "BLUE");
    assert_eq!(role_changes(&calls), (vec!["BLUE".to_owned()], vec![]));
    assert_eq!(named(&calls, "community.add_role")[0].args[0], "\"ADA\"");
    assert!(answer(&calls).contains("Added **Blue**."));
    let calls = w.press(ada(&["BLUE"]), 1, "BLUE");
    assert_eq!(role_changes(&calls), (vec![], vec!["BLUE".to_owned()]));
    assert!(answer(&calls).contains("Removed **Blue**."));
}

#[test]
fn single_buttons_swap() {
    let mut w = World::new();
    w.colors("single");
    let calls = w.press(ada(&["RED", "VIP"]), 1, "GREEN");
    assert_eq!(
        role_changes(&calls),
        (vec!["GREEN".to_owned()], vec!["RED".to_owned()])
    );
    assert!(answer(&calls).contains("Added **Green**, removed **Red**."));
}

#[test]
fn add_only_and_remove_only_buttons() {
    let mut w = World::new();
    w.colors("add-only");
    let calls = w.press(ada(&["BLUE"]), 1, "BLUE");
    assert_eq!(role_changes(&calls), (vec![], vec![]));
    assert!(answer(&calls).contains("Nothing changed."));

    let mut w = World::new();
    w.colors("remove-only");
    let calls = w.press(ada(&[]), 1, "BLUE");
    assert_eq!(role_changes(&calls), (vec![], vec![]));
    let calls = w.press(ada(&["BLUE"]), 1, "BLUE");
    assert_eq!(role_changes(&calls), (vec![], vec!["BLUE".to_owned()]));
}

#[test]
fn selects_in_each_mode() {
    let mut w = World::new();
    w.colors("multiple");
    let calls = w.pick(ada(&["BLUE", "RED"]), 1, &["RED", "GREEN"]);
    assert_eq!(
        role_changes(&calls),
        (vec!["GREEN".to_owned()], vec!["BLUE".to_owned()])
    );
    assert!(answer(&calls).contains("Added **Green**, removed **Blue**."));

    let mut w = World::new();
    w.colors("single");
    let calls = w.pick(ada(&["BLUE"]), 1, &["RED"]);
    assert_eq!(
        role_changes(&calls),
        (vec!["RED".to_owned()], vec!["BLUE".to_owned()])
    );

    let mut w = World::new();
    w.colors("add-only");
    let calls = w.pick(ada(&["BLUE"]), 1, &["RED"]);
    assert_eq!(role_changes(&calls), (vec!["RED".to_owned()], vec![]));

    let mut w = World::new();
    w.colors("remove-only");
    let calls = w.pick(ada(&["BLUE", "RED"]), 1, &["RED", "GREEN"]);
    assert_eq!(role_changes(&calls), (vec![], vec!["RED".to_owned()]));
}

#[test]
fn a_required_role_is_required() {
    let mut w = World::new();
    w.colors("multiple");
    w.command(
        member("MODERATOR", &[]),
        "menu edit",
        vec![O::I("menu", 1), O::Role("required-role", "VIP")],
    );
    let calls = w.press(ada(&[]), 1, "BLUE");
    assert!(
        answer(&calls).contains("only for members with <@&VIP>"),
        "{}",
        answer(&calls)
    );
    assert_eq!(role_changes(&calls), (vec![], vec![]));
    let calls = w.press(ada(&["VIP"]), 1, "BLUE");
    assert_eq!(role_changes(&calls).0, ["BLUE"]);
}

#[test]
fn the_maximum_is_kept() {
    let mut w = World::new();
    w.colors("multiple");
    w.command(
        member("MODERATOR", &[]),
        "menu edit",
        vec![O::I("menu", 1), O::I("max", 2)],
    );
    let calls = w.press(ada(&["BLUE", "RED"]), 1, "GREEN");
    assert!(
        answer(&calls).contains("at most 2 roles from this menu"),
        "{}",
        answer(&calls)
    );
    assert_eq!(role_changes(&calls), (vec![], vec![]));
    let calls = w.pick(ada(&[]), 1, &["BLUE", "RED", "GREEN"]);
    assert!(answer(&calls).contains("at most 2"));
}

#[test]
fn the_hosts_refusal_reads_as_words() {
    let mut w = World::new();
    w.colors("multiple");
    testing::answer(
        "community.add_role",
        Err::<(), _>(HostError {
            code: "FORBIDDEN".to_owned(),
            detail: None,
            retry_after_ms: None,
        }),
    );
    let calls = w.pick(ada(&["BLUE"]), 1, &["RED", "GREEN"]);
    let a = answer(&calls);
    assert!(
        a.contains("I couldn't give you **Red**: I need Manage Roles"),
        "{a}"
    );
    assert!(a.contains("Added **Green**, removed **Blue**."), "{a}");
}

#[test]
fn menus_work_after_a_restart() {
    let mut w = World::new();
    w.colors("single");
    let mut again = w.restart();
    let calls = again.press(ada(&["BLUE"]), 1, "RED");
    assert_eq!(
        role_changes(&calls),
        (vec!["RED".to_owned()], vec!["BLUE".to_owned()])
    );
    let calls = again.pick(ada(&[]), 1, &["GREEN"]);
    assert_eq!(role_changes(&calls).0, ["GREEN"]);
}

#[test]
fn a_deleted_menu_or_stray_click_is_answered() {
    let mut w = World::new();
    let calls = w.press(ada(&[]), 9, "BLUE");
    assert!(answer(&calls).contains("This role menu was deleted"));
    w.colors("multiple");
    let calls = w.press(ada(&[]), 1, "VIP");
    assert!(answer(&calls).contains("no longer on this menu"));
    // Ids the bot never made stay unanswered.
    let _ = testing::calls();
    let calls = w.component_raw("r:nonsense");
    assert!(calls.is_empty());
}

#[test]
fn a_role_deleted_while_the_bot_was_away_comes_off_at_the_click() {
    let mut w = World::new();
    w.colors("multiple");
    let without_red: Vec<Role> = roles().into_iter().filter(|r| r.role_id != "RED").collect();
    w.with_roles(without_red);
    let calls = w.component_raw("r:1:RED");
    assert!(
        answer(&calls).contains("That role no longer exists"),
        "{}",
        answer(&calls)
    );
    assert_eq!(
        named(&calls, "messages.edit").len(),
        1,
        "the menu is redrawn"
    );
    assert!(!w.db().load(1).unwrap().has("RED"));
    assert_eq!(role_changes(&calls), (vec![], vec![]));
}

impl World {
    /// A press with whatever roles were queued (none: the read fails over to an empty list).
    fn component_raw(&mut self, custom_id: &str) -> Vec<Call> {
        self.component(member("ADA", &[]), custom_id, 2, &[])
    }
}
