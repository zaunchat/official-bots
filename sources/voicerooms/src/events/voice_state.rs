//! Someone joined, left or moved between voice channels (a mute or unmute comes here too). A
//! room they left loses them (and may change hands, open up again or start its grace); a room
//! they joined gains them; a hub they joined makes them a room. The host does not say which
//! channel a member left, so the bot goes by the rooms it last saw them in. An event handed
//! over twice changes nothing.

use zaun_bot::prelude::*;

use crate::{VoiceRooms, rooms};

pub fn handle(bot: &mut VoiceRooms, ctx: &Context, state: &VoiceStateChange) {
    let member = state.member_id.as_str();
    if member.is_empty() || ctx.is_me(member) {
        return;
    }
    let now = state.channel_id.as_deref();
    for room in bot.rooms_with(member) {
        if Some(room.channel.as_str()) != now {
            rooms::left(bot, ctx, &room.channel, member);
        }
    }
    let Some(channel) = now else {
        bot.in_hub.remove(member);
        return;
    };
    if bot.room(channel).is_some() {
        bot.in_hub.remove(member);
        rooms::joined(bot, ctx, channel, member);
    } else if bot.db.settings().hub(channel).is_some() {
        // Muting in the hub is no second join.
        if bot.in_hub.get(member).is_some_and(|h| h == channel) {
            return;
        }
        bot.in_hub.insert(member.to_owned(), channel.to_owned());
        rooms::hub_joined(bot, ctx, member, channel);
    } else {
        bot.in_hub.remove(member);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::kv::Memory;
    use zaun_bot::testing;

    use super::*;
    use crate::clock::set_now;
    use crate::model::Room;
    use crate::testkit::*;

    /// Joining the hub, mute toggles there, the move into the room, leaving: one room made,
    /// the member counted once, the grace started when they leave.
    #[test]
    fn a_whole_visit() {
        testing::reset();
        set_now(0);
        let memory = Memory::new();
        let (mut bot, armed) = with_hub(&memory, None);
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member("SAM", Some(HUB))),
        );
        testing::answer(
            "channels.create",
            Ok::<_, HostError>(channel("R1", "voice", Some(CAT))),
        );
        handle(&mut bot, &ctx(), &voice("SAM", Some(HUB)));
        let mut muted = voice("SAM", Some(HUB));
        muted.self_mute = true;
        handle(&mut bot, &ctx(), &muted);
        let calls = testing::calls();
        assert_eq!(
            named(&calls, "channels.create").len(),
            1,
            "a mute is no second join"
        );
        // The move: a leave, then a join of the room.
        handle(&mut bot, &ctx(), &voice("SAM", None));
        handle(&mut bot, &ctx(), &voice("SAM", Some("R1")));
        handle(&mut bot, &ctx(), &voice("SAM", Some("R1")));
        let room = bot.room("R1").unwrap();
        assert_eq!(room.occupants, ["SAM"]);
        assert_eq!(room.reserved_until, 0);
        assert!(armed.borrow().find("~timers:empty:R1").is_none());
        handle(&mut bot, &ctx(), &voice("SAM", Some("ELSEWHERE")));
        assert!(bot.room("R1").unwrap().occupants.is_empty());
        assert!(armed.borrow().find("~timers:empty:R1").is_some());
    }

    /// The bot's own voice stay and unknown channels are none of its business.
    #[test]
    fn the_bot_itself_and_other_channels_are_ignored() {
        testing::reset();
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, None);
        handle(&mut bot, &ctx(), &voice(ME, Some(HUB)));
        handle(&mut bot, &ctx(), &voice("SAM", Some("GENERAL-VOICE")));
        assert!(testing::calls().is_empty());
    }

    /// Moving from one room straight to another leaves the first.
    #[test]
    fn a_move_between_rooms_leaves_the_first() {
        testing::reset();
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, None);
        let mut a = Room::new("RA", "SAM", HUB, 0);
        a.join("SAM");
        a.join("ANA");
        bot.save(a);
        bot.save(Room::new("RB", "BO", HUB, 0));
        handle(&mut bot, &ctx(), &voice("ANA", Some("RB")));
        assert_eq!(bot.room("RA").unwrap().occupants, ["SAM"]);
        assert_eq!(bot.room("RB").unwrap().occupants, ["ANA"]);
    }
}
