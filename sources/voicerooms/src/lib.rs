//! Voice rooms: "join to create" voice channels. When a member joins a hub the staff set up,
//! the bot makes them their own voice channel, named after them, moves them into it (or, when
//! it may not move them, keeps it for them a while and says where it is), and gives them
//! `/room` and a panel of buttons to rename it, set a user limit, lock, hide, invite, kick and
//! hand it over. When the owner leaves, the room goes to whoever is still in it; an empty room
//! is deleted after a short grace. On every start the bot checks the rooms it made against
//! who is really in them, and it never deletes a channel it did not make.
//!
//! How the code is laid out (every official bot follows it):
//!
//! - `lib.rs` (this file): the bot's state, its [`EventHandler`] impl (ready, voice, channels,
//!   timers) and its [`Framework`] impl, whose router (`commands::router`) hands each command,
//!   button, select and modal to its handler.
//! - `commands/`: `/voicerooms` for the staff and `/room` for owners, one file per
//!   sub-command.
//! - `components/`: the room panel's buttons, member pickers and forms.
//! - `events/`: voice states, deleted channels, timers, and the start-up check.
//! - `rooms.rs`: making, filling, emptying and deleting rooms, with the host calls they make.
//! - `actions.rs`: what an owner can do to their room, shared by `/room` and the panel.
//! - `standing.rs`: whom the bot can act on (the owner and members at or above its top role
//!   it cannot); `setup.rs`: the setup check, what the bot lacks where and why.
//! - `model.rs`: the settings, a room and their rules, with no host calls (tested natively).
//! - `store.rs`, `clock.rs`: storage and time, behind seams tests use.
//! - `text.rs`: the bot's words.

pub mod actions;
pub mod clock;
mod commands;
mod components;
mod events;
pub mod model;
pub mod rooms;
pub mod setup;
pub mod standing;
pub mod store;
mod text;

use std::collections::{BTreeMap, HashMap, HashSet};

use zaun_bot::Scheduler;
use zaun_bot::framework::{Framework, Router};
use zaun_bot::kv::Store;
use zaun_bot::prelude::*;
use zaun_bot::schedule::NAMESPACE;

use crate::clock::Alarms;
use crate::model::{Cooldowns, Room};
use crate::store::{Backing, Db};

/// The bot's state. Everything that must outlive the instance is in storage; the rooms are
/// read from it once and written through on every change.
pub struct VoiceRooms {
    /// Storage.
    pub db: Db,
    /// Each empty room's deletion, kept in storage so a restart re-arms it.
    pub timers: Scheduler<Backing, Alarms>,
    /// When each member last had a room made.
    pub cooldowns: Cooldowns,
    /// Members the bot saw in a hub, so a mute or unmute there is not a second join.
    pub in_hub: HashMap<Id, Id>,
    /// Members out of the bot's reach it already logged, so the log says it once.
    pub out_of_reach: HashSet<Id>,
    /// The rooms, by channel id (read from storage on first use).
    rooms: Option<BTreeMap<Id, Room>>,
}

impl Default for VoiceRooms {
    fn default() -> Self {
        Self::with(Backing::default(), Alarms::default())
    }
}

impl VoiceRooms {
    /// Over `backing` and `alarms` (memory and recorded timers in tests).
    #[must_use]
    pub fn with(backing: Backing, alarms: Alarms) -> Self {
        let timers = Scheduler::with(Store::with_backend(NAMESPACE, backing.clone()), alarms);
        Self {
            db: Db::new(backing),
            timers,
            cooldowns: Cooldowns::default(),
            in_hub: HashMap::new(),
            out_of_reach: HashSet::new(),
            rooms: None,
        }
    }

    fn rooms_mut(&mut self) -> &mut BTreeMap<Id, Room> {
        let db = &self.db;
        self.rooms.get_or_insert_with(|| {
            db.all_rooms()
                .into_iter()
                .map(|r| (r.channel.clone(), r))
                .collect()
        })
    }

    /// Every room, in channel id order.
    pub fn rooms(&mut self) -> Vec<Room> {
        self.rooms_mut().values().cloned().collect()
    }

    /// Room `channel`.
    pub fn room(&mut self, channel: &str) -> Option<Room> {
        self.rooms_mut().get(channel).cloned()
    }

    /// The room `member` owns.
    pub fn owned_by(&mut self, member: &str) -> Option<Room> {
        self.rooms_mut()
            .values()
            .find(|r| r.owner == member)
            .cloned()
    }

    /// The rooms `member` is in, as the bot last saw.
    pub fn rooms_with(&mut self, member: &str) -> Vec<Room> {
        self.rooms_mut()
            .values()
            .filter(|r| r.has(member))
            .cloned()
            .collect()
    }

    /// Keeps `room`, in memory and in storage.
    pub fn save(&mut self, room: Room) {
        if let Err(e) = self.db.save_room(&room) {
            zaun_bot::Log.warn(format!("room {} not saved: {}", room.channel, e.code));
        }
        self.rooms_mut().insert(room.channel.clone(), room);
    }

    /// Forgets room `channel` and its deletion timer.
    pub fn forget(&mut self, channel: &str) {
        self.db.forget_room(channel);
        let _ = self.timers.cancel(&rooms::empty_timer(channel));
        self.rooms_mut().remove(channel);
    }
}

impl EventHandler for VoiceRooms {
    fn ready(&mut self, ctx: &Context, _: Ready) -> Result {
        events::ready::handle(self, ctx);
        Ok(())
    }

    fn voice_state_update(&mut self, ctx: &Context, state: VoiceStateChange) -> Result {
        events::voice_state::handle(self, ctx, &state);
        Ok(())
    }

    fn channel_delete(&mut self, _: &Context, channel_id: Id) -> Result {
        events::channel_deleted::handle(self, &channel_id);
        Ok(())
    }

    fn timer(&mut self, ctx: &Context, id: u64, tag: String) -> Result {
        events::timer::handle(self, ctx, id, &tag);
        Ok(())
    }
}

impl Framework for VoiceRooms {
    fn router() -> Router<Self> {
        commands::router()
    }
}

export_bot!(App<VoiceRooms>);

/// What tests share: a bot over memory and recorded timers, contexts, members.
#[cfg(test)]
pub(crate) mod testkit {
    #![allow(clippy::unwrap_used)]

    use std::cell::RefCell;
    use std::rc::Rc;

    use zaun_bot::InteractionContext;
    use zaun_bot::kv::Memory;
    use zaun_bot::permissions::EVERYONE_ROLE_ID;
    use zaun_bot::prelude::*;
    use zaun_bot::raw::community_settings::CommunityInfo;
    use zaun_bot::testing;
    use zaun_bot::types::{Channel, Role};

    use crate::VoiceRooms;
    use crate::clock::{Alarms, Armed};
    use crate::model::{Hub, Settings};
    use crate::store::Backing;

    pub const HUB: &str = "HUB";
    pub const CAT: &str = "CAT";
    pub const ME: &str = "BOTMEMBER";

    /// A bot over `memory`, and what its timers armed.
    pub fn bot(memory: &Memory) -> (VoiceRooms, Rc<RefCell<Armed>>) {
        let armed = Rc::new(RefCell::new(Armed::default()));
        let bot = VoiceRooms::with(Backing::Memory(memory.clone()), Alarms::Fake(armed.clone()));
        (bot, armed)
    }

    /// A bot over `memory` with one hub (`HUB`, rooms in `CAT`), and optionally a notice
    /// channel.
    pub fn with_hub(memory: &Memory, notice: Option<&str>) -> (VoiceRooms, Rc<RefCell<Armed>>) {
        let (bot, armed) = bot(memory);
        let mut s = Settings::default();
        s.hubs.push(Hub {
            channel: HUB.into(),
            category: Some(CAT.into()),
            template: None,
            limit: None,
        });
        s.notice = notice.map(str::to_owned);
        bot.db.save_settings(&s).unwrap();
        (bot, armed)
    }

    pub fn ctx() -> Context {
        Context {
            me: Some(Ready {
                bot_id: "BOT".into(),
                member_id: ME.into(),
                community_id: "COMMUNITY".into(),
            }),
        }
    }

    pub fn member(id: &str, voice: Option<&str>) -> Member {
        Member {
            member_id: id.into(),
            display_name: format!("{id}-name"),
            role_ids: vec![],
            joined_at: 0,
            bot_id: None,
            voice_channel: voice.map(str::to_owned),
            status_text: None,
            status_emoji: None,
        }
    }

    pub fn channel(id: &str, kind: &str, parent: Option<&str>) -> Channel {
        Channel {
            channel_id: id.into(),
            name: id.to_lowercase(),
            kind: kind.into(),
            topic: None,
            parent_id: parent.map(str::to_owned),
            position: 0,
            participants: vec![],
            retention: None,
        }
    }

    pub fn voice(member: &str, channel: Option<&str>) -> VoiceStateChange {
        VoiceStateChange {
            member_id: member.into(),
            channel_id: channel.map(str::to_owned),
            self_mute: false,
            self_deaf: false,
            server_mute: false,
            server_deaf: false,
        }
    }

    pub fn interaction(member: &str, voice: Option<&str>) -> InteractionContext {
        InteractionContext {
            id: "I".into(),
            bot_id: "BOT".into(),
            channel_id: "TEXT".into(),
            member: self::member(member, voice),
            app_permissions: 0,
            locale: None,
            message: None,
            created_at: 0,
        }
    }

    pub fn host_error(code: &str) -> HostError {
        HostError {
            code: code.into(),
            detail: None,
            retry_after_ms: None,
        }
    }

    pub const OWNER: &str = "OWNER";

    pub fn role(id: &str, position: u32, managed_by: Option<&str>) -> Role {
        Role {
            role_id: id.into(),
            name: id.to_lowercase(),
            color: None,
            position,
            permissions: 0,
            managed_by: managed_by.map(str::to_owned),
        }
    }

    /// Queues what [`crate::standing::Standing::read`] asks the host, in its order: the
    /// community (owned by `OWNER`), the roles (`MODS` at 3, `ADMINS` at 8, the bot's own
    /// `BOTROLE` at `top`) and the bot's member record (through a cleared member cache).
    pub fn standing(top: u32) {
        ctx().members().clear();
        testing::answer(
            "community_settings.get",
            Ok::<_, HostError>(CommunityInfo {
                community_id: "COMMUNITY".into(),
                name: "c".into(),
                description: None,
                icon: None,
                languages: vec![],
                categories: vec![],
                rules: vec![],
                owner_id: OWNER.into(),
                member_count: 3,
                system_channel_id: None,
                default_slowmode_s: 0,
                review_failure: "open".into(),
            }),
        );
        testing::answer(
            "community.list_roles",
            Ok::<_, HostError>(vec![
                role(EVERYONE_ROLE_ID, 0, None),
                role("MODS", 3, None),
                role("BOTROLE", top, Some("BOT")),
                role("ADMINS", 8, None),
            ]),
        );
        let mut me = member(ME, None);
        me.bot_id = Some("BOT".into());
        me.role_ids = vec!["BOTROLE".into()];
        testing::answer("community.get_member", Ok::<_, HostError>(me));
    }

    /// Queues the host's answer to the next permissions question.
    pub fn perms(bits: Permissions) {
        testing::answer("access.permissions_of", Ok::<u64, HostError>(bits.bits()));
    }

    /// The calls named `name` among `calls`.
    pub fn named<'a>(
        calls: &'a [zaun_bot::testing::Call],
        name: &str,
    ) -> Vec<&'a zaun_bot::testing::Call> {
        calls.iter().filter(|c| c.name == name).collect()
    }
}
