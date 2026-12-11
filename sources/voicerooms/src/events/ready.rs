//! The bot is connected (after every start, and again after a reconnection). It re-arms the
//! deletions it had planned, then checks every room it made against the community: a room
//! whose channel is gone is forgotten, who is really in each room is read again (so a room is
//! never deleted with people in it, nor kept empty forever after the host restarted), a room
//! whose owner left while the bot was away goes to whoever is in it, and an empty one starts
//! its grace. Hubs whose channel is gone stop being hubs. Doing it twice changes nothing.

use std::collections::HashMap;

use zaun_bot::prelude::*;

use crate::VoiceRooms;
use crate::rooms::{self, empty_timer, sync_everyone};

/// The most members read to see who is in the rooms. Past it, the bot asks about each member
/// it last saw in a room instead.
pub const SCAN_MAX: usize = 20_000;

pub fn handle(bot: &mut VoiceRooms, ctx: &Context) {
    if let Err(e) = bot.timers.restore() {
        ctx.log().warn(format!("timers not restored: {}", e.code));
    }
    reconcile(bot, ctx);
}

/// Whether `member` is in voice channel `room` now. Unsure (the host would not say) counts as
/// yes: a room is never deleted on a guess.
fn still_there(ctx: &Context, member: &str, room: &str) -> bool {
    match ctx.community().members().fetch(member) {
        Ok(m) => m.voice_channel.as_deref() == Some(room),
        Err(e) => e.code != "NOT_FOUND",
    }
}

/// Checks the hubs and every room against the community.
pub fn reconcile(bot: &mut VoiceRooms, ctx: &Context) {
    let community = ctx.community();
    let channels = community.channels().fetch_all().ok();
    if let Some(list) = &channels {
        let mut settings = bot.db.settings();
        let before = settings.hubs.len();
        settings
            .hubs
            .retain(|h| list.iter().any(|c| c.channel_id == h.channel));
        if settings.hubs.len() != before {
            let _ = bot.db.save_settings(&settings);
        }
    }
    let rooms = bot.rooms();
    if rooms.is_empty() {
        return;
    }
    // Who is in which room, from the member list (the host fills in a member's voice channel
    // for a bot that can see it).
    let mut found: HashMap<Id, Vec<Id>> = HashMap::new();
    let mut complete = true;
    for (i, m) in community.members().list().enumerate() {
        if i >= SCAN_MAX {
            complete = false;
            break;
        }
        match m {
            Ok(m) => {
                if let Some(v) = m.voice_channel.as_ref()
                    && rooms.iter().any(|r| &r.channel == v)
                {
                    found.entry(v.clone()).or_default().push(m.member_id);
                }
            }
            Err(_) => {
                complete = false;
                break;
            }
        }
    }
    for mut room in rooms {
        if let Some(list) = &channels
            && !list.iter().any(|c| c.channel_id == room.channel)
        {
            ctx.log()
                .info(format!("room {} is gone: forgotten", room.channel));
            bot.forget(&room.channel);
            continue;
        }
        let mut now_in = found.remove(&room.channel).unwrap_or_default();
        if !complete {
            let known: Vec<Id> = room
                .occupants
                .iter()
                .chain(std::iter::once(&room.owner))
                .cloned()
                .collect();
            for m in known {
                if !now_in.contains(&m) && still_there(ctx, &m, &room.channel) {
                    now_in.push(m);
                }
            }
        }
        // Those still in, in the order they came, then those the bot missed.
        let mut occupants: Vec<Id> = room
            .occupants
            .iter()
            .filter(|m| now_in.contains(m))
            .cloned()
            .collect();
        for m in now_in {
            if !occupants.contains(&m) {
                occupants.push(m);
            }
        }
        room.occupants = occupants;
        if room.has(&room.owner) {
            room.reserved_until = 0;
        } else if let Some(next) = room.occupants.first().cloned() {
            let old = room.owner.clone();
            room.set_owner(&next);
            rooms::handed_over(ctx, &room, &old, &next);
        }
        if let Err(e) = sync_everyone(&mut room) {
            ctx.log()
                .warn(format!("access of {} not set: {}", room.channel, e.code));
        }
        let empty = room.occupants.is_empty();
        bot.save(room.clone());
        if empty {
            rooms::arm_deletion(bot, &room);
        } else {
            let _ = bot.timers.cancel(&empty_timer(&room.channel));
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::kv::Memory;
    use zaun_bot::testing;
    use zaun_bot::types::{Channel, Member};

    use super::*;
    use crate::clock::set_now;
    use crate::model::Room;
    use crate::testkit::*;

    fn channels(ids: &[&str]) -> core::result::Result<Vec<Channel>, HostError> {
        Ok(ids
            .iter()
            .map(|id| channel(id, "voice", Some(CAT)))
            .collect())
    }

    fn members(list: &[(&str, Option<&str>)]) -> core::result::Result<Vec<Member>, HostError> {
        Ok(list.iter().map(|(id, v)| member(id, *v)).collect())
    }

    /// After a restart (a new bot over the same storage): the room whose channel went is
    /// forgotten, the occupancy comes from the member list, an owner who left while the bot
    /// was away hands the room on, an emptied room starts its grace, a gone hub is dropped,
    /// and the deletion planned before the restart is armed again.
    #[test]
    fn a_restart_checks_every_room() {
        testing::reset();
        set_now(1_000);
        let memory = Memory::new();
        {
            let (mut before, _) = with_hub(&memory, None);
            let mut kept = Room::new("R1", "SAM", HUB, 0);
            kept.join("SAM");
            kept.join("ANA");
            before.save(kept);
            let mut emptied = Room::new("R2", "BO", HUB, 0);
            emptied.join("BO");
            before.save(emptied);
            before.save(Room::new("GONE", "EVE", HUB, 0));
            before.save(Room::new("R3", "ZED", HUB, 0));
            let r3 = before.room("R3").unwrap();
            rooms::arm_deletion(&mut before, &r3);
        }
        let (mut bot, armed) = bot(&memory);
        testing::answer("community.list_channels", channels(&["R1", "R2", "R3"]));
        testing::answer(
            "community.list_members",
            members(&[
                ("SAM", None),
                ("ANA", Some("R1")),
                ("NEW", Some("R1")),
                ("BO", None),
            ]),
        );
        handle(&mut bot, &ctx());
        let r1 = bot.room("R1").unwrap();
        assert_eq!(r1.occupants, ["ANA", "NEW"]);
        assert_eq!(r1.owner, "ANA");
        assert!(bot.room("GONE").is_none());
        assert!(bot.room("R2").unwrap().occupants.is_empty());
        assert!(
            bot.db.settings().hubs.is_empty(),
            "the hub's channel is gone"
        );
        let armed = armed.borrow();
        assert!(
            armed.find("~timers:empty:R2").is_some(),
            "emptied while away"
        );
        assert!(
            armed.find("~timers:empty:R3").is_some(),
            "re-armed from storage"
        );
        assert!(armed.find("~timers:empty:R1").is_none());
        let calls = testing::calls();
        assert!(
            named(&calls, "channels.delete").is_empty(),
            "nothing deleted on start"
        );
        // Twice is the same.
        drop(armed);
        testing::answer(
            "community.list_channels",
            channels(&["R1", "R2", "R3", HUB]),
        );
        testing::answer(
            "community.list_members",
            members(&[("ANA", Some("R1")), ("NEW", Some("R1"))]),
        );
        reconcile(&mut bot, &ctx());
        assert_eq!(bot.room("R1").unwrap().occupants, ["ANA", "NEW"]);
        assert_eq!(bot.room("R1").unwrap().owner, "ANA");
    }

    /// When the member list can't be read, each member last seen in a room is asked about,
    /// and one the host won't answer for is kept: no room is deleted on a guess.
    #[test]
    fn without_the_list_each_member_is_asked() {
        testing::reset();
        let memory = Memory::new();
        let (mut bot, armed) = with_hub(&memory, None);
        let mut room = Room::new("R1", "SAM", HUB, 0);
        room.join("SAM");
        room.join("ANA");
        room.join("BO");
        bot.save(room);
        testing::answer("community.list_channels", channels(&["R1", HUB]));
        testing::answer(
            "community.list_members",
            Err::<Vec<Member>, _>(host_error("NOT_GRANTED")),
        );
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member("SAM", None)),
        );
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member("ANA", Some("R1"))),
        );
        testing::answer(
            "community.get_member",
            Err::<Member, _>(host_error("RATE_LIMITED")),
        );
        reconcile(&mut bot, &ctx());
        let room = bot.room("R1").unwrap();
        assert_eq!(room.occupants, ["ANA", "BO"]);
        assert_eq!(room.owner, "ANA");
        assert!(armed.borrow().find("~timers:empty:R1").is_none());
    }

    /// A channel the bot did not make is never touched, even inside the rooms' category.
    #[test]
    fn channels_it_did_not_make_are_left_alone() {
        testing::reset();
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, None);
        bot.save(Room::new("R1", "SAM", HUB, 0));
        testing::answer(
            "community.list_channels",
            channels(&["R1", HUB, "STAFF-VOICE"]),
        );
        reconcile(&mut bot, &ctx());
        for c in testing::calls() {
            assert!(!c.args.iter().any(|a| a.contains("STAFF-VOICE")), "{c:?}");
        }
        crate::rooms::delete_if_empty(&mut bot, &ctx(), "STAFF-VOICE");
        assert!(named(&testing::calls(), "channels.delete").is_empty());
    }
}
