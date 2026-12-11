//! Whole flows on the SDK's fake host: commands, presses and picks routed through the real
//! [`App`] and router, storage in memory (a "restart" is a new bot over the same memory), and
//! the host calls each makes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod clicks;
mod events;
mod flows;
mod safety;

use zaun_bot::framework::App;
use zaun_bot::kv::Memory;
use zaun_bot::prelude::*;
use zaun_bot::raw::community_settings::CommunityInfo;
use zaun_bot::testing::{self, Call};
use zaun_bot::types::{
    CommandData, CommandKind, ComponentData, InteractionData, OptionKind, OptionValue,
    ReceivedOption, Resolved,
};

use crate::SelfRoles;
use crate::store::Db;

pub const BOT: &str = "BOT";
pub const OWNER: &str = "OWNER";

pub fn role(
    id: &str,
    name: &str,
    position: u32,
    perms: Permissions,
    managed: Option<&str>,
) -> Role {
    Role {
        role_id: id.to_owned(),
        name: name.to_owned(),
        color: None,
        position,
        permissions: perms.bits(),
        managed_by: managed.map(str::to_owned),
    }
}

/// The community's roles: the bot's own at 10; plain roles below it; a moderator role below
/// it with Ban Members; one above it; another bot's.
pub fn roles() -> Vec<Role> {
    vec![
        role(
            zaun_bot::permissions::EVERYONE_ROLE_ID,
            "@everyone",
            0,
            Permissions::SEND_MESSAGES,
            None,
        ),
        role("VIP", "VIP", 1, Permissions::NONE, None),
        role("BLUE", "Blue", 2, Permissions::NONE, None),
        role("RED", "Red", 3, Permissions::NONE, None),
        role("GREEN", "Green", 4, Permissions::NONE, None),
        role("MOD", "Mods", 5, Permissions::BAN_MEMBERS, None),
        role("ME", "Self-roles", 10, Permissions::MANAGE_ROLES, Some(BOT)),
        role("HIGH", "Admins", 12, Permissions::NONE, None),
        role("OTHER", "Music", 3, Permissions::NONE, Some("OTHERBOT")),
    ]
}

pub fn member(id: &str, roles: &[&str]) -> Member {
    Member {
        member_id: id.to_owned(),
        display_name: id.to_lowercase(),
        role_ids: roles.iter().map(|r| (*r).to_owned()).collect(),
        joined_at: 0,
        bot_id: None,
        voice_channel: None,
        status_text: None,
        status_emoji: None,
    }
}

fn ctx(member: Member) -> zaun_bot::InteractionContext {
    zaun_bot::InteractionContext {
        id: "I".to_owned(),
        bot_id: BOT.to_owned(),
        channel_id: "HERE".to_owned(),
        member,
        app_permissions: 0,
        locale: None,
        message: None,
        created_at: 0,
    }
}

/// An option value for a command.
pub enum O {
    S(&'static str, &'static str),
    I(&'static str, i64),
    Role(&'static str, &'static str),
    Channel(&'static str, &'static str),
}

/// The bot, its storage, and the fake host's queued answers.
pub struct World {
    pub memory: Memory,
    pub app: App<SelfRoles>,
}

impl World {
    pub fn new() -> Self {
        testing::reset();
        Self::over(Memory::new())
    }

    pub fn over(memory: Memory) -> Self {
        let app = App::<SelfRoles> {
            state: SelfRoles {
                db: Db::memory(memory.clone()),
            },
            ..Default::default()
        };
        Self { memory, app }
    }

    /// The same storage under a new instance, as after a restart or an update.
    pub fn restart(&self) -> Self {
        Self::over(self.memory.clone())
    }

    pub fn db(&self) -> &Db {
        &self.app.state.db
    }

    /// Queues the community's roles for the next read.
    pub fn with_roles(&self, list: Vec<Role>) {
        testing::answer("community.list_roles", Ok::<_, HostError>(list));
    }

    /// `/roles <path>` by `who`, with `options`. Returns the host calls it made.
    pub fn command(&mut self, who: Member, path: &str, options: Vec<O>) -> Vec<Call> {
        let mut parts = path.split(' ');
        let first = parts.next().unwrap();
        let (group, sub) = match parts.next() {
            Some(s) => (Some(first.to_owned()), Some(s.to_owned())),
            None => (None, Some(first.to_owned())),
        };
        let all = roles();
        let mut resolved = Resolved {
            members: vec![],
            roles: vec![],
            channels: vec![],
            messages: vec![],
            attachments: vec![],
        };
        let options = options
            .into_iter()
            .map(|o| {
                let (name, kind, value) = match o {
                    O::S(n, v) => (n, OptionKind::String, OptionValue::Text(v.to_owned())),
                    O::I(n, v) => (n, OptionKind::Integer, OptionValue::Integer(v)),
                    O::Role(n, id) => {
                        if let Some(r) = all.iter().find(|r| r.role_id == id) {
                            resolved.roles.push(r.clone());
                        }
                        (n, OptionKind::Role, OptionValue::Id(id.to_owned()))
                    }
                    O::Channel(n, id) => (n, OptionKind::Channel, OptionValue::Id(id.to_owned())),
                };
                ReceivedOption {
                    name: name.to_owned(),
                    kind,
                    value,
                    focused: false,
                }
            })
            .collect();
        let data = CommandData {
            command_id: "CMD".to_owned(),
            name: "roles".to_owned(),
            kind: CommandKind::ChatInput,
            group,
            sub_command: sub,
            options,
            resolved,
            target_id: None,
        };
        let i = Interaction::new(ctx(who), InteractionData::Command(data));
        self.app.interaction(&Context::default(), i);
        testing::calls()
    }

    fn component(&mut self, who: Member, custom_id: &str, kind: u8, values: &[&str]) -> Vec<Call> {
        let data = ComponentData {
            custom_id: custom_id.to_owned(),
            component_type: kind,
            values: values.iter().map(|v| (*v).to_owned()).collect(),
            resolved: Resolved {
                members: vec![],
                roles: vec![],
                channels: vec![],
                messages: vec![],
                attachments: vec![],
            },
        };
        let i = Interaction::new(ctx(who), InteractionData::Component(data));
        self.app.interaction(&Context::default(), i);
        testing::calls()
    }

    /// `who` presses `role`'s button on menu `menu` (the roles are read once).
    pub fn press(&mut self, who: Member, menu: u32, role: &str) -> Vec<Call> {
        self.with_roles(roles());
        self.component(who, &format!("r:{menu}:{role}"), 2, &[])
    }

    /// `who` picks `values` in menu `menu`'s select.
    pub fn pick(&mut self, who: Member, menu: u32, values: &[&str]) -> Vec<Call> {
        self.with_roles(roles());
        self.component(who, &format!("s:{menu}"), 3, values)
    }

    /// The owner is `owner` for the next check.
    pub fn owner_is(&self, owner: &str) {
        let info = CommunityInfo {
            community_id: "COMM".to_owned(),
            name: "Test".to_owned(),
            description: None,
            icon: None,
            languages: vec![],
            categories: vec![],
            rules: vec![],
            owner_id: owner.to_owned(),
            member_count: 3,
            system_channel_id: None,
            default_slowmode_s: 0,
            review_failure: "open".to_owned(),
        };
        testing::answer("community_settings.get", Ok::<_, HostError>(info));
    }

    /// Makes menu "Colors" (#1) with Blue, Red and Green, in `mode`, as a moderator would.
    pub fn colors(&mut self, mode: &'static str) {
        let calls = self.command(
            member("MODERATOR", &[]),
            "menu create",
            vec![
                O::S("title", "Colors"),
                O::S("mode", mode),
                O::S("style", "both"),
            ],
        );
        assert!(
            answer(&calls).contains("Role menu #1 is up"),
            "{}",
            answer(&calls)
        );
        for r in ["BLUE", "RED", "GREEN"] {
            self.with_roles(roles());
            let calls = self.command(
                member("MODERATOR", &[]),
                "menu add",
                vec![O::I("menu", 1), O::Role("role", r)],
            );
            assert!(answer(&calls).contains("Added **"), "{}", answer(&calls));
        }
    }
}

/// The text of the interaction's answer (its first response or follow-up).
pub fn answer(calls: &[Call]) -> String {
    calls
        .iter()
        .find(|c| c.name == "interactions.respond" || c.name == "interactions.followup")
        .map(|c| c.args[1].clone())
        .unwrap_or_default()
}

/// The `(name, args)` of the calls named `name`.
pub fn named<'a>(calls: &'a [Call], name: &str) -> Vec<&'a Call> {
    calls.iter().filter(|c| c.name == name).collect()
}

/// The role ids given (`community.add_role`) and taken (`community.remove_role`).
pub fn role_changes(calls: &[Call]) -> (Vec<String>, Vec<String>) {
    let ids = |n: &str| {
        named(calls, n)
            .iter()
            .map(|c| c.args[1].trim_matches('"').to_owned())
            .collect::<Vec<_>>()
    };
    (ids("community.add_role"), ids("community.remove_role"))
}
