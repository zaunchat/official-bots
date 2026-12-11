//! The moderators' side: creating, filling, editing, deleting and reposting menus, and the
//! messages each change makes.

use super::*;
use crate::model::{Mode, Style};

fn moderator() -> Member {
    member("MODERATOR", &[])
}

#[test]
fn create_posts_an_empty_menu_and_saves_it() {
    let mut w = World::new();
    let calls = w.command(
        moderator(),
        "menu create",
        vec![
            O::S("title", "  Pronouns "),
            O::S("description", "Pick yours"),
            O::S("mode", "single"),
            O::S("style", "select"),
            O::Role("required-role", "VIP"),
            O::I("max", 2),
            O::Channel("channel", "ROLES"),
        ],
    );
    let send = named(&calls, "messages.send");
    assert_eq!(send.len(), 1);
    assert_eq!(send[0].args[0], "\"ROLES\"");
    assert!(
        send[0].args[1].contains("No roles yet"),
        "{}",
        send[0].args[1]
    );
    let a = answer(&calls);
    assert!(a.contains("Role menu #1 is up in <#ROLES>"), "{a}");
    assert!(
        a.contains("EPHEMERAL") || a.to_lowercase().contains("ephemeral"),
        "{a}"
    );
    let m = w.db().load(1).unwrap();
    assert_eq!(m.title, "Pronouns");
    assert_eq!(m.mode, Mode::Single);
    assert_eq!(m.style, Style::Select);
    assert_eq!(m.required_role.as_deref(), Some("VIP"));
    assert_eq!(m.max, Some(2));
    assert_eq!(m.message.as_deref(), Some("FAKE"));
}

#[test]
fn a_refused_post_keeps_nothing() {
    let mut w = World::new();
    testing::answer(
        "messages.send",
        Err::<String, _>(HostError {
            code: "FORBIDDEN".to_owned(),
            detail: None,
            retry_after_ms: None,
        }),
    );
    let calls = w.command(moderator(), "menu create", vec![O::S("title", "Colors")]);
    assert!(answer(&calls).contains("I couldn't post the menu in <#HERE> (FORBIDDEN)"));
    assert!(w.db().all().is_empty());
}

#[test]
fn adding_roles_edits_the_message() {
    let mut w = World::new();
    w.command(moderator(), "menu create", vec![O::S("title", "Colors")]);
    w.with_roles(roles());
    let calls = w.command(
        moderator(),
        "menu add",
        vec![
            O::I("menu", 1),
            O::Role("role", "BLUE"),
            O::S("label", "Blue team"),
            O::S("emoji", "🔵"),
            O::S("description", "The calm ones"),
        ],
    );
    assert!(answer(&calls).contains("Added **Blue team** on menu #1."));
    let edit = named(&calls, "messages.edit");
    assert_eq!(edit.len(), 1);
    assert_eq!(edit[0].args[1], "\"FAKE\"");
    assert!(edit[0].args[2].contains("r:1:BLUE"), "{}", edit[0].args[2]);
    assert!(edit[0].args[2].contains("The calm ones"));
    // Again: an update, not a second entry.
    w.with_roles(roles());
    let calls = w.command(
        moderator(),
        "menu add",
        vec![
            O::I("menu", 1),
            O::Role("role", "BLUE"),
            O::S("emoji", "💙"),
        ],
    );
    assert!(answer(&calls).contains("Updated **Blue team**"));
    let m = w.db().load(1).unwrap();
    assert_eq!(m.roles.len(), 1);
    assert_eq!(m.roles[0].emoji.as_deref(), Some("💙"));
    assert_eq!(m.roles[0].description.as_deref(), Some("The calm ones"));
}

#[test]
fn a_full_menu_takes_no_more() {
    let mut w = World::new();
    w.colors("multiple");
    let mut m = w.db().load(1).unwrap();
    m.style = Style::Both;
    while m.roles.len() < 20 {
        let mut e = m.roles[0].clone();
        e.role_id = format!("X{}", m.roles.len());
        m.roles.push(e);
    }
    w.db().save(&m).unwrap();
    let mut list = roles();
    list.push(role("NEW", "New", 2, Permissions::NONE, None));
    w.with_roles(list);
    let calls = w.command(
        moderator(),
        "menu add",
        vec![O::I("menu", 1), O::Role("role", "NEW")],
    );
    assert!(
        answer(&calls).contains("holds 20 roles already"),
        "{}",
        answer(&calls)
    );
    // And a style that holds fewer than it has is refused.
    let mut m = w.db().load(1).unwrap();
    m.style = Style::Buttons;
    m.roles.push(m.roles[0].clone());
    w.db().save(&m).unwrap();
    let calls = w.command(
        moderator(),
        "menu edit",
        vec![O::I("menu", 1), O::S("style", "both")],
    );
    assert!(
        answer(&calls).contains("holds at most 20"),
        "{}",
        answer(&calls)
    );
}

#[test]
fn remove_takes_a_role_off() {
    let mut w = World::new();
    w.colors("multiple");
    let calls = w.command(
        moderator(),
        "menu remove",
        vec![O::I("menu", 1), O::Role("role", "RED")],
    );
    assert!(answer(&calls).contains("Took **Red** off menu #1"));
    assert_eq!(named(&calls, "messages.edit").len(), 1);
    assert!(!w.db().load(1).unwrap().has("RED"));
    // Members keep it: nothing is taken from anyone.
    assert!(named(&calls, "community.remove_role").is_empty());
    let calls = w.command(
        moderator(),
        "menu remove",
        vec![O::I("menu", 1), O::Role("role", "RED")],
    );
    assert!(answer(&calls).contains("not on menu #1"));
}

#[test]
fn edit_changes_rules_and_clears() {
    let mut w = World::new();
    w.colors("multiple");
    let calls = w.command(
        moderator(),
        "menu edit",
        vec![
            O::I("menu", 1),
            O::S("title", "Team colors"),
            O::S("mode", "add-only"),
            O::Role("required-role", "VIP"),
            O::I("max", 1),
        ],
    );
    assert!(answer(&calls).contains("Menu #1 is updated."));
    assert!(named(&calls, "messages.edit")[0].args[2].contains("Team colors"));
    let m = w.db().load(1).unwrap();
    assert_eq!(
        (m.mode, m.max, m.required_role.as_deref()),
        (Mode::AddOnly, Some(1), Some("VIP"))
    );
    w.command(
        moderator(),
        "menu edit",
        vec![O::I("menu", 1), O::S("clear", "required-role")],
    );
    w.command(
        moderator(),
        "menu edit",
        vec![O::I("menu", 1), O::S("clear", "max")],
    );
    let m = w.db().load(1).unwrap();
    assert_eq!((m.max, m.required_role), (None, None));
    let calls = w.command(moderator(), "menu edit", vec![O::I("menu", 1)]);
    assert!(answer(&calls).contains("unchanged"));
    assert!(named(&calls, "messages.edit").is_empty());
}

#[test]
fn a_menu_whose_message_is_gone_says_to_repost() {
    let mut w = World::new();
    w.colors("multiple");
    testing::answer(
        "messages.edit",
        Err::<(), _>(HostError {
            code: "NOT_FOUND".to_owned(),
            detail: None,
            retry_after_ms: None,
        }),
    );
    let calls = w.command(
        moderator(),
        "menu edit",
        vec![O::I("menu", 1), O::S("title", "New")],
    );
    assert!(
        answer(&calls).contains("/roles menu repost"),
        "{}",
        answer(&calls)
    );
    assert!(w.db().load(1).unwrap().message.is_none());
    // Repost in another channel puts it back.
    testing::answer("messages.send", Ok::<_, HostError>("M2".to_owned()));
    let calls = w.command(
        moderator(),
        "menu repost",
        vec![O::I("menu", 1), O::Channel("channel", "ELSEWHERE")],
    );
    assert!(answer(&calls).contains("Role menu #1 is up in <#ELSEWHERE>"));
    let send = named(&calls, "messages.send");
    assert_eq!(send[0].args[0], "\"ELSEWHERE\"");
    assert!(send[0].args[1].contains("r:1:BLUE"));
    assert!(
        named(&calls, "messages.delete").is_empty(),
        "no old message to delete"
    );
    let m = w.db().load(1).unwrap();
    assert_eq!(
        (m.channel.as_str(), m.message.as_deref()),
        ("ELSEWHERE", Some("M2"))
    );
}

#[test]
fn repost_moves_and_deletes_the_old_message() {
    let mut w = World::new();
    w.colors("multiple");
    testing::answer("messages.send", Ok::<_, HostError>("M2".to_owned()));
    let calls = w.command(
        moderator(),
        "menu repost",
        vec![O::I("menu", 1), O::Channel("channel", "NEW")],
    );
    let del = named(&calls, "messages.delete");
    assert_eq!(del.len(), 1);
    assert_eq!(
        (del[0].args[0].as_str(), del[0].args[1].as_str()),
        ("\"HERE\"", "\"FAKE\"")
    );
}

#[test]
fn delete_and_list() {
    let mut w = World::new();
    let calls = w.command(moderator(), "menu list", vec![]);
    assert!(answer(&calls).contains("No role menus yet"));
    w.colors("single");
    let calls = w.command(moderator(), "menu list", vec![]);
    assert!(
        answer(&calls).contains("#1 Colors · 3 roles · single · in <#HERE>"),
        "{}",
        answer(&calls)
    );
    let calls = w.command(moderator(), "menu delete", vec![O::I("menu", 1)]);
    assert!(answer(&calls).contains("Deleted role menu #1"));
    assert_eq!(named(&calls, "messages.delete").len(), 1);
    assert!(w.db().load(1).is_none());
    let calls = w.command(moderator(), "menu delete", vec![O::I("menu", 1)]);
    assert!(answer(&calls).contains("There is no role menu #1"));
}

#[test]
fn suggestions_list_menus() {
    let mut w = World::new();
    w.colors("multiple");
    let data = CommandData {
        command_id: "CMD".to_owned(),
        name: "roles".to_owned(),
        kind: CommandKind::ChatInput,
        group: Some("menu".to_owned()),
        sub_command: Some("add".to_owned()),
        options: vec![ReceivedOption {
            name: "menu".to_owned(),
            kind: OptionKind::Integer,
            value: OptionValue::Text("col".to_owned()),
            focused: true,
        }],
        resolved: Resolved {
            members: vec![],
            roles: vec![],
            channels: vec![],
            messages: vec![],
            attachments: vec![],
        },
        target_id: None,
    };
    let i = zaun_bot::AutocompleteInteraction::new(super::ctx(moderator()), data);
    let choices = crate::commands::roles::autocomplete(&mut w.app.state, &Context::default(), &i);
    assert_eq!(choices.len(), 1);
    assert!(matches!(choices[0].value, ChoiceValue::Integer(1)));
}
