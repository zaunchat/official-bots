//! What the tests share: a bot over memory and a fake clock, members, roles, channels, and the
//! interactions a member makes (a command, a click, a form), all against the SDK's fake host.
#![allow(clippy::unwrap_used, dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use zaun_bot::kv::Memory;
use zaun_bot::prelude::*;
use zaun_bot::types::{
    CommandData, CommandKind, ComponentData, ModalData, ModalValue, OptionKind, OptionValue,
    ReceivedOption, Resolved,
};
use zaun_bot::{InteractionContext, Permissions as P};

use crate::Verify;
use crate::settings::Settings;
use crate::store::{Backing, Clockwork, FakeTimers};

pub const ROLE: &str = "VERIFIED";
pub const PANEL: &str = "PANEL";
pub const LOG: &str = "LOG";
pub const BOT_MEMBER: &str = "BOTM";

/// A bot, its storage and its timers, with the clock at `now`.
pub struct Kit {
    pub bot: Verify,
    pub memory: Memory,
    pub timers: Rc<RefCell<FakeTimers>>,
}

impl Kit {
    pub fn new(now: u64) -> Self {
        zaun_bot::testing::reset();
        let _ = crate::upload::taken();
        crate::upload::refuse(false);
        crate::clock::set(now);
        let memory = Memory::new();
        let timers = Rc::new(RefCell::new(FakeTimers::default()));
        let bot = Verify::with(
            Backing::Memory(memory.clone()),
            Clockwork::Fake(timers.clone()),
            Rng::seeded(42),
        );
        Self {
            bot,
            memory,
            timers,
        }
    }

    /// A set-up bot: role, panel and staff log, with `f` changing the settings.
    pub fn ready(now: u64, f: impl FnOnce(&mut Settings)) -> Self {
        let kit = Self::new(now);
        let mut s = Settings {
            role: Some(ROLE.to_owned()),
            channel: Some(PANEL.to_owned()),
            panel: Some("PANELMSG".to_owned()),
            log: Some(LOG.to_owned()),
            ..Settings::default()
        };
        f(&mut s);
        kit.bot.db.save_settings(&s).unwrap();
        let _ = zaun_bot::testing::calls();
        kit
    }

    /// The bot as it starts again over the same storage, with fresh timers.
    pub fn restart(&mut self) {
        self.timers = Rc::new(RefCell::new(FakeTimers::default()));
        self.bot = Verify::with(
            Backing::Memory(self.memory.clone()),
            Clockwork::Fake(self.timers.clone()),
            Rng::seeded(7),
        );
    }

    /// The tags armed now.
    pub fn armed(&self) -> Vec<String> {
        self.timers
            .borrow()
            .armed
            .iter()
            .map(|a| a.tag.clone())
            .collect()
    }

    /// The id of the timer armed under `tag`.
    pub fn timer_id(&self, tag: &str) -> u64 {
        self.timers
            .borrow()
            .armed
            .iter()
            .find(|a| a.tag == tag)
            .map(|a| a.id)
            .unwrap()
    }
}

/// The context of a running bot.
pub fn ctx() -> Context {
    Context {
        me: Some(zaun_bot::types::Ready {
            bot_id: "BOT".to_owned(),
            member_id: BOT_MEMBER.to_owned(),
            community_id: "COMMUNITY".to_owned(),
        }),
    }
}

pub fn member(id: &str, roles: &[&str]) -> Member {
    Member {
        member_id: id.to_owned(),
        display_name: format!("Name of {id}"),
        role_ids: roles.iter().map(|r| (*r).to_owned()).collect(),
        joined_at: crate::clock::now_ms(),
        bot_id: None,
        voice_channel: None,
        status_text: None,
        status_emoji: None,
    }
}

pub fn role(id: &str, position: u32, permissions: P) -> Role {
    Role {
        role_id: id.to_owned(),
        name: format!("R{id}"),
        color: None,
        position,
        permissions: permissions.bits(),
        managed_by: None,
    }
}

pub fn channel(id: &str, kind: &str) -> Channel {
    Channel {
        channel_id: id.to_owned(),
        name: format!("c-{id}"),
        kind: kind.to_owned(),
        topic: None,
        parent_id: None,
        position: 0,
        participants: vec![],
        retention: None,
    }
}

fn icx(who: &Member, channel: &str) -> InteractionContext {
    InteractionContext {
        id: "I".to_owned(),
        bot_id: "BOT".to_owned(),
        channel_id: channel.to_owned(),
        member: who.clone(),
        app_permissions: 0,
        locale: None,
        message: None,
        created_at: 0,
    }
}

pub fn empty() -> Resolved {
    Resolved {
        members: vec![],
        roles: vec![],
        channels: vec![],
        messages: vec![],
        attachments: vec![],
    }
}

/// An option of a command.
pub enum Opt {
    Text(&'static str, &'static str),
    Int(&'static str, i64),
    Channel(&'static str, Channel),
    Role(&'static str, Role),
}

/// `/verify <sub>` with `options`, by `who`.
pub fn command(sub: &str, who: &Member, options: Vec<Opt>) -> CommandInteraction {
    let mut resolved = empty();
    let options = options
        .into_iter()
        .map(|o| {
            let (name, kind, value) = match o {
                Opt::Text(n, v) => (n, OptionKind::String, OptionValue::Text(v.to_owned())),
                Opt::Int(n, v) => (n, OptionKind::Integer, OptionValue::Integer(v)),
                Opt::Channel(n, c) => {
                    let id = c.channel_id.clone();
                    resolved.channels.push(c);
                    (n, OptionKind::Channel, OptionValue::Id(id))
                }
                Opt::Role(n, r) => {
                    let id = r.role_id.clone();
                    resolved.roles.push(r);
                    (n, OptionKind::Role, OptionValue::Id(id))
                }
            };
            ReceivedOption {
                name: name.to_owned(),
                kind,
                value,
                focused: false,
            }
        })
        .collect();
    CommandInteraction::new(
        icx(who, "STAFFROOM"),
        CommandData {
            command_id: "CMD".to_owned(),
            name: "verify".to_owned(),
            kind: CommandKind::ChatInput,
            group: None,
            sub_command: Some(sub.to_owned()),
            options,
            resolved,
            target_id: None,
        },
    )
}

/// `who` pressing the button `custom_id` in the panel's channel.
pub fn click(custom_id: &str, who: &Member) -> ComponentInteraction {
    ComponentInteraction::new(
        icx(who, PANEL),
        ComponentData {
            custom_id: custom_id.to_owned(),
            component_type: 2,
            values: vec![],
            resolved: empty(),
        },
    )
}

/// `who` sending the form `custom_id` with `answer`.
pub fn form(custom_id: &str, who: &Member, answer: &str) -> ModalInteraction {
    ModalInteraction::new(
        icx(who, PANEL),
        ModalData {
            custom_id: custom_id.to_owned(),
            components: vec![ModalValue {
                id: None,
                custom_id: crate::components::answer::FIELD.to_owned(),
                component_type: 4,
                value: Some(answer.to_owned()),
                values: vec![],
            }],
            resolved: empty(),
        },
    )
}

/// The calls named `name`.
pub fn named<'a>(
    calls: &'a [zaun_bot::testing::Call],
    name: &str,
) -> Vec<&'a zaun_bot::testing::Call> {
    calls.iter().filter(|c| c.name == name).collect()
}

/// Every answer to the interaction, as printed.
pub fn answers(calls: &[zaun_bot::testing::Call]) -> String {
    calls
        .iter()
        .filter(|c| c.name.starts_with("interactions."))
        .map(|c| c.args.join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}
