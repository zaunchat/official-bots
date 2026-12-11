//! Rooms coming and going, with the host calls they make: a member joining a hub gets a room
//! (or is sent back to the one they have), joins and leaves keep each room's occupants, owner
//! and `@everyone` access right, and an empty room is deleted once its grace ends. Only
//! channels the bot made and stored are ever deleted.

use std::time::Duration;

use zaun_bot::channel_admin::{EVERYONE, channels};
use zaun_bot::prelude::*;
use zaun_bot::types::{OverrideTarget, PermissionOverride};

use crate::clock::now_ms;
use crate::model::{self, BOT_ALLOW, MAX_ROOMS, MEMBER_ALLOW, Room};
use crate::standing::{Reach, Standing};
use crate::{VoiceRooms, text};

/// The scheduler name of room `channel`'s deletion.
#[must_use]
pub fn empty_timer(channel: &str) -> String {
    format!("empty:{channel}")
}

/// How long a deletion that the host refused waits before it is tried again.
const RETRY_MS: u64 = 5 * 60 * 1_000;

/// Posts `text` in the notice channel, notifying `member`, when one is set.
pub fn notice(bot: &VoiceRooms, ctx: &Context, member: &str, text: String) {
    let Some(channel) = bot.db.settings().notice else {
        return;
    };
    let message = CreateMessage::new().content(text).mention_member(member);
    if let Err(e) = ctx.send(channel.as_str(), message) {
        ctx.log()
            .warn(format!("notice for {member} not posted: {}", e.code));
    }
}

/// Lets `member` see and join `room`.
///
/// # Errors
/// The host's refusal (`FORBIDDEN` for a member whose role is above the bot's).
pub fn let_in(room: &str, member: &str) -> Result<(), HostError> {
    channels::set_overrides(
        room,
        &[PermissionOverride::member(member, MEMBER_ALLOW.bits(), 0)],
        &[],
    )
}

/// Keeps `member` from joining `room`.
///
/// # Errors
/// The host's refusal.
pub fn keep_out(room: &str, member: &str) -> Result<(), HostError> {
    channels::set_overrides(
        room,
        &[PermissionOverride::member(
            member,
            0,
            Permissions::CONNECT.bits(),
        )],
        &[],
    )
}

/// Takes `member`'s own override off `room`.
///
/// # Errors
/// The host's refusal.
pub fn clear(room: &str, member: &str) -> Result<(), HostError> {
    channels::set_overrides(room, &[], &[OverrideTarget::Member(member.to_owned())])
}

/// Writes what `@everyone` is denied in `room` (hidden, locked, full) when it changed, and
/// records it.
///
/// # Errors
/// The host's refusal.
pub fn sync_everyone(room: &mut Room) -> Result<(), HostError> {
    let deny = room.everyone_deny().bits();
    if deny == room.denied {
        return Ok(());
    }
    channels::set_overrides(
        &room.channel,
        &[PermissionOverride::role(EVERYONE, 0, deny)],
        &[],
    )?;
    room.denied = deny;
    Ok(())
}

/// Arms the deletion of empty `room` (grace from now, or its reservation's end).
pub fn arm_deletion(bot: &mut VoiceRooms, room: &Room) {
    let grace = u64::from(bot.db.settings().grace_s) * 1_000;
    let now = now_ms();
    let at = room.delete_at(now, grace);
    let name = empty_timer(&room.channel);
    if let Err(e) = bot
        .timers
        .schedule(&name, Duration::from_millis(at - now), "")
    {
        zaun_bot::Log.warn(format!(
            "deletion of {} not armed: {}",
            room.channel, e.code
        ));
    }
}

/// `member` joined hub `hub`: the room they own, or a new one, made, kept and moved into.
pub fn hub_joined(bot: &mut VoiceRooms, ctx: &Context, member_id: &str, hub: &str) {
    let settings = bot.db.settings();
    let Some(hub) = settings.hub(hub).cloned() else {
        return;
    };
    let community = ctx.community();
    let member = match community.members().fetch(member_id) {
        Ok(m) => m,
        Err(e) => {
            ctx.log()
                .warn(format!("no room for {member_id}: not read ({})", e.code));
            return;
        }
    };
    if member.is_bot() {
        return;
    }
    // The owner, and members whose top role is at or above the bot's, can't be moved or given
    // an override (the host refuses): their room is made all the same, and waits for them.
    let reach = Standing::read(ctx).reach(member_id, &member.role_ids);
    // One room each: a member who has one goes back to it.
    if let Some(room) = bot.owned_by(member_id) {
        if !reach.acts() || member.voice().set_channel(&room.channel).is_err() {
            notice(bot, ctx, member_id, text::go_back(member_id, &room.channel));
        }
        return;
    }
    if bot.rooms().len() >= MAX_ROOMS {
        notice(bot, ctx, member_id, text::too_many_rooms(member_id));
        return;
    }
    let now = now_ms();
    let cooldown = u64::from(settings.cooldown_s) * 1_000;
    if let Err(wait) = bot.cooldowns.check(member_id, now, cooldown) {
        notice(bot, ctx, member_id, text::cooldown(member_id, wait));
        return;
    }
    let name = model::room_name(&settings.template_for(&hub), &member.display_name);
    let parent = hub.category.clone().or_else(|| {
        community
            .channels()
            .fetch(&hub.channel)
            .ok()
            .and_then(|c| c.parent_id)
    });
    // Only the bot's own override: the room starts open, and the bot keeps managing it when
    // it is hidden or locked later.
    let overrides = ctx.me().map(|me| {
        vec![PermissionOverride::member(
            &me.member_id,
            BOT_ALLOW.bits(),
            0,
        )]
    });
    let new = NewChannel {
        kind: "voice".to_owned(),
        name,
        topic: None,
        parent_id: parent,
        position: None,
        slowmode_s: None,
        overrides,
    };
    let channel = match community.channels().create(&new) {
        Ok(c) => c,
        Err(e) => {
            ctx.log()
                .warn(format!("room for {member_id} not made: {}", e.code));
            notice(bot, ctx, member_id, text::not_made(member_id, &e.code));
            return;
        }
    };
    bot.cooldowns.made(member_id, now, cooldown);
    let mut room = Room::new(&channel.channel_id, member_id, &hub.channel, now);
    room.limit = hub.limit;
    room.reserved_until = now + u64::from(settings.reserve_s) * 1_000;
    // A room the bot cannot remember is a room it could never clean up: undo it.
    if let Err(e) = bot.db.save_room(&room) {
        ctx.log().warn(format!(
            "room {} not kept ({}): deleted",
            room.channel, e.code
        ));
        let _ = ctx.channel(room.channel.as_str()).delete();
        notice(bot, ctx, member_id, text::not_made(member_id, &e.code));
        return;
    }
    // The owner keeps their way in whatever the room becomes. A member out of the bot's
    // reach cannot be given an override: their own permissions decide.
    if reach.acts()
        && let Err(e) = let_in(&room.channel, member_id)
    {
        ctx.log().info(format!(
            "owner {member_id} not let in by override: {}",
            e.code
        ));
    }
    if let Err(e) = sync_everyone(&mut room) {
        ctx.log()
            .warn(format!("access of {} not set: {}", room.channel, e.code));
    }
    let channel_id = room.channel.clone();
    bot.save(room.clone());
    arm_deletion(bot, &room);
    if !reach.acts() {
        out_of_reach(bot, ctx, member_id, reach);
        // The owner holds every permission; anyone else needs their roles to let them in.
        let can_join = reach == Reach::Owner
            || member
                .permissions_in(Some(&channel_id))
                .map_or(true, |p| p.contains(MEMBER_ALLOW));
        notice(
            bot,
            ctx,
            member_id,
            text::walk_over(member_id, &channel_id, settings.reserve_s, reach, can_join),
        );
        return;
    }
    if let Err(e) = member.voice().set_channel(&channel_id) {
        ctx.log()
            .info(format!("{member_id} not moved to {channel_id}: {}", e.code));
        notice(
            bot,
            ctx,
            member_id,
            text::join_yourself(member_id, &channel_id, settings.reserve_s),
        );
    }
}

/// Logs, once per member while the bot runs, that `member` is out of its reach.
fn out_of_reach(bot: &mut VoiceRooms, ctx: &Context, member: &str, reach: Reach) {
    if !bot.out_of_reach.insert(member.to_owned()) {
        return;
    }
    let who = if reach == Reach::Owner {
        "the community owner"
    } else {
        "at or above my top role"
    };
    ctx.log().info(format!(
        "{member} is {who}: I make their rooms but don't move them or set their access"
    ));
}

/// `member` is now in room `channel`.
pub fn joined(bot: &mut VoiceRooms, ctx: &Context, channel: &str, member_id: &str) {
    let Some(mut room) = bot.room(channel) else {
        return;
    };
    if !room.join(member_id) {
        return;
    }
    let _ = bot.timers.cancel(&empty_timer(channel));
    // Past the limit (two joined at once, or a member the lock could not stop): whoever has
    // no right to stay is sent off. Members out of the bot's reach stay; the host decides.
    if room.over_limit() && !room.may_exceed(member_id) {
        let gone = ctx.community().members().fetch(member_id).is_ok_and(|m| {
            Standing::read(ctx).reach(member_id, &m.role_ids).acts()
                && m.voice().disconnect().is_ok()
        });
        if gone {
            room.leave(member_id);
        }
    }
    if let Err(e) = sync_everyone(&mut room) {
        ctx.log()
            .warn(format!("access of {channel} not set: {}", e.code));
    }
    bot.save(room);
}

/// `member` is no longer in room `channel`: the room may change hands, open up again, or
/// start its grace.
pub fn left(bot: &mut VoiceRooms, ctx: &Context, channel: &str, member_id: &str) {
    let Some(mut room) = bot.room(channel) else {
        return;
    };
    let Some(left) = room.leave(member_id) else {
        return;
    };
    if let Some(owner) = &left.new_owner {
        handed_over(ctx, &room, member_id, owner);
    }
    if let Err(e) = sync_everyone(&mut room) {
        ctx.log()
            .warn(format!("access of {channel} not set: {}", e.code));
    }
    bot.save(room.clone());
    if left.empty {
        arm_deletion(bot, &room);
    }
}

/// The overrides after `room` went from `old` to `new` (its owner field already says `new`):
/// the new owner let in, the old one's override taken off unless they were invited.
/// Members out of the bot's reach get no override and keep theirs (it set none).
pub fn handed_over(ctx: &Context, room: &Room, old: &str, new: &str) {
    let standing = Standing::read(ctx);
    if standing.reach_id(ctx, new).acts()
        && let Err(e) = let_in(&room.channel, new)
    {
        ctx.log().info(format!(
            "new owner {new} not let in by override: {}",
            e.code
        ));
    }
    if !room.invited.iter().any(|m| m == old) && standing.reach_id(ctx, old).acts() {
        let _ = clear(&room.channel, old);
    }
    ctx.log()
        .info(format!("room {} went from {old} to {new}", room.channel));
}

/// Room `channel`'s deletion came due: deleted when nobody is in it and it waits for no one;
/// armed again otherwise.
pub fn delete_if_empty(bot: &mut VoiceRooms, ctx: &Context, channel: &str) {
    let Some(room) = bot.room(channel) else {
        return;
    };
    let now = now_ms();
    if !room.occupants.is_empty() {
        return;
    }
    if !room.deletable(now) {
        arm_deletion(bot, &room);
        return;
    }
    match ctx.channel(channel).delete() {
        Ok(()) => {
            ctx.log().info(format!("empty room {channel} deleted"));
            bot.forget(channel);
        }
        Err(e) if e.code == "NOT_FOUND" => bot.forget(channel),
        Err(e) => {
            ctx.log()
                .warn(format!("empty room {channel} not deleted: {}", e.code));
            let _ = bot
                .timers
                .schedule(&empty_timer(channel), Duration::from_millis(RETRY_MS), "");
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::kv::Memory;
    use zaun_bot::testing;

    use super::*;
    use crate::clock::set_now;
    use crate::testkit::*;

    fn made(id: &str) -> core::result::Result<Channel, HostError> {
        Ok(channel(id, "voice", Some(CAT)))
    }

    /// Joining the hub makes a room in the hub's category with only the bot's own override,
    /// lets the owner in, keeps the room, arms its wait, and moves the member there.
    #[test]
    fn joining_a_hub_makes_a_room_and_moves_the_member() {
        testing::reset();
        set_now(1_000_000);
        let memory = Memory::new();
        let (mut bot, armed) = with_hub(&memory, None);
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member("SAM", Some(HUB))),
        );
        testing::answer("channels.create", made("R1"));
        hub_joined(&mut bot, &ctx(), "SAM", HUB);
        let calls = testing::calls();
        let create = named(&calls, "channels.create");
        assert_eq!(create.len(), 1);
        let new = &create[0].args[0];
        assert!(new.contains("kind: \"voice\""), "{new}");
        assert!(new.contains("name: \"SAM-name's room\""), "{new}");
        assert!(new.contains("parent-id: Some(\"CAT\")"), "{new}");
        assert!(
            new.contains(&format!("Member(\"{ME}\")")),
            "the bot keeps its access: {new}"
        );
        assert!(!new.contains("Role("), "the room starts open: {new}");
        let set = named(&calls, "channels.set_overrides");
        assert_eq!(
            set.len(),
            1,
            "only the owner's override: nothing denied yet"
        );
        assert!(set[0].args[1].contains("Member(\"SAM\")"));
        let moved = named(&calls, "voice_moderation.move_");
        assert_eq!(moved[0].args, ["\"SAM\"", "\"R1\""]);
        assert!(named(&calls, "messages.send").is_empty());
        let room = bot.room("R1").unwrap();
        assert_eq!(room.owner, "SAM");
        assert_eq!(room.reserved_until, 1_000_000 + 60_000);
        assert!(memory.dump().iter().any(|(k, _)| k == "room:R1"));
        assert_eq!(armed.borrow().find("~timers:empty:R1").unwrap().1, 60_000);
    }

    /// A member the bot may not move gets their room kept for them, and a notice where to go.
    #[test]
    fn a_member_who_cannot_be_moved_is_told_where_their_room_is() {
        testing::reset();
        set_now(5_000);
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, Some("NOTICE"));
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member("ADMIN", Some(HUB))),
        );
        testing::answer("channels.create", made("R1"));
        testing::answer(
            "channels.set_overrides",
            Err::<(), _>(host_error("FORBIDDEN")),
        );
        testing::answer(
            "voice_moderation.move_",
            Err::<(), _>(host_error("FORBIDDEN")),
        );
        hub_joined(&mut bot, &ctx(), "ADMIN", HUB);
        let calls = testing::calls();
        let send = named(&calls, "messages.send");
        assert_eq!(send.len(), 1);
        assert_eq!(send[0].args[0], "\"NOTICE\"");
        assert!(send[0].args[1].contains("<#R1>"), "{}", send[0].args[1]);
        assert!(send[0].args[1].contains("60 seconds"));
        assert!(send[0].args[1].contains("\"ADMIN\""), "it notifies them");
        assert!(bot.room("R1").is_some(), "the room is kept for them");
    }

    /// The owner joins the hub: their room is made and theirs, nothing the host would refuse
    /// is tried (no override for them, no move), they are told where it is, and the room
    /// waits for them its reserve time, then goes if they never came. Logged once.
    #[test]
    fn the_owner_gets_a_room_waiting_and_a_notice() {
        testing::reset();
        set_now(1_000_000);
        let memory = Memory::new();
        let (mut bot, armed) = with_hub(&memory, Some("NOTICE"));
        ctx().members().clear();
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member(OWNER, Some(HUB))),
        );
        standing(5);
        testing::answer("channels.create", made("R1"));
        hub_joined(&mut bot, &ctx(), OWNER, HUB);
        let calls = testing::calls();
        assert_eq!(named(&calls, "channels.create").len(), 1);
        assert!(
            named(&calls, "channels.set_overrides").is_empty(),
            "no override for the owner"
        );
        assert!(
            named(&calls, "voice_moderation.move_").is_empty(),
            "no move"
        );
        let send = named(&calls, "messages.send");
        assert_eq!(send.len(), 1);
        assert_eq!(send[0].args[0], "\"NOTICE\"");
        assert!(send[0].args[1].contains("<#R1>"), "{}", send[0].args[1]);
        assert!(send[0].args[1].contains("community owner"));
        assert!(send[0].args[1].contains("\"OWNER\""), "it notifies them");
        let logged = named(&calls, "log.write");
        assert_eq!(logged.len(), 1, "{logged:?}");
        assert!(logged[0].args[1].contains("community owner"));
        assert!(!logged[0].args[1].contains("FORBIDDEN"));
        let room = bot.room("R1").unwrap();
        assert_eq!(room.owner, OWNER);
        assert_eq!(room.reserved_until, 1_000_000 + 60_000);
        assert_eq!(armed.borrow().find("~timers:empty:R1").unwrap().1, 60_000);

        // Back in the hub: sent back to their room, again without a move, and not logged again.
        bot.in_hub.clear();
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member(OWNER, Some(HUB))),
        );
        standing(5);
        hub_joined(&mut bot, &ctx(), OWNER, HUB);
        let calls = testing::calls();
        assert!(named(&calls, "voice_moderation.move_").is_empty());
        assert!(named(&calls, "channels.create").is_empty());
        assert!(named(&calls, "messages.send")[0].args[1].contains("<#R1>"));
        assert!(named(&calls, "log.write").is_empty(), "logged once");

        // Still waiting while they walk over; gone once the wait is over and nobody came.
        set_now(1_030_000);
        delete_if_empty(&mut bot, &ctx(), "R1");
        assert!(named(&testing::calls(), "channels.delete").is_empty());
        assert!(bot.room("R1").is_some());
        set_now(1_060_000);
        delete_if_empty(&mut bot, &ctx(), "R1");
        assert_eq!(
            named(&testing::calls(), "channels.delete")[0].args,
            ["\"R1\""]
        );
        assert!(bot.room("R1").is_none());
    }

    /// An administrator whose role is above the bot's (the usual case): their room is made
    /// and theirs, no override or move is tried, and they are told where it is.
    #[test]
    fn an_admin_above_the_bot_is_told_where_their_room_is() {
        testing::reset();
        set_now(0);
        let memory = Memory::new();
        let (mut bot, armed) = with_hub(&memory, Some("NOTICE"));
        ctx().members().clear();
        let mut admin = member("BOSS", Some(HUB));
        admin.role_ids = vec!["ADMINS".into()];
        testing::answer("community.get_member", Ok::<_, HostError>(admin));
        standing(5);
        testing::answer("channels.create", made("R1"));
        perms(Permissions::KNOWN);
        hub_joined(&mut bot, &ctx(), "BOSS", HUB);
        let calls = testing::calls();
        assert!(named(&calls, "channels.set_overrides").is_empty());
        assert!(named(&calls, "voice_moderation.move_").is_empty());
        let said = &named(&calls, "messages.send")[0].args[1];
        assert!(
            said.contains("<#R1>") && said.contains("join it yourself"),
            "{said}"
        );
        let logged = named(&calls, "log.write");
        assert_eq!(logged.len(), 1);
        assert!(logged[0].args[1].contains("at or above my top role"));
        assert_eq!(bot.room("R1").unwrap().owner, "BOSS");
        assert_eq!(armed.borrow().find("~timers:empty:R1").unwrap().1, 60_000);
    }

    /// A member above the bot whose roles don't let them connect is told so.
    #[test]
    fn a_member_above_the_bot_who_cannot_connect_is_told() {
        testing::reset();
        set_now(0);
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, Some("NOTICE"));
        ctx().members().clear();
        let mut admin = member("BOSS", Some(HUB));
        admin.role_ids = vec!["ADMINS".into()];
        testing::answer("community.get_member", Ok::<_, HostError>(admin));
        standing(5);
        testing::answer("channels.create", made("R1"));
        perms(Permissions::VIEW_CHANNEL);
        hub_joined(&mut bot, &ctx(), "BOSS", HUB);
        let calls = testing::calls();
        assert!(named(&calls, "channels.set_overrides").is_empty());
        assert!(named(&calls, "voice_moderation.move_").is_empty());
        let said = &named(&calls, "messages.send")[0].args[1];
        assert!(said.contains("don't let you connect"), "{said}");
        assert!(bot.room("R1").is_some());
    }

    /// A member below the bot, with the bot's standing known: let in and moved, as before.
    #[test]
    fn a_member_below_the_bot_is_let_in_and_moved() {
        testing::reset();
        set_now(0);
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, Some("NOTICE"));
        ctx().members().clear();
        let mut sam = member("SAM", Some(HUB));
        sam.role_ids = vec!["MODS".into()];
        testing::answer("community.get_member", Ok::<_, HostError>(sam));
        standing(5);
        testing::answer("channels.create", made("R1"));
        hub_joined(&mut bot, &ctx(), "SAM", HUB);
        let calls = testing::calls();
        let set = named(&calls, "channels.set_overrides");
        assert_eq!(set.len(), 1);
        assert!(set[0].args[1].contains("Member(\"SAM\")"));
        assert_eq!(
            named(&calls, "voice_moderation.move_")[0].args,
            ["\"SAM\"", "\"R1\""]
        );
        assert!(named(&calls, "messages.send").is_empty());
        assert!(named(&calls, "log.write").is_empty());
    }

    /// One room each, and not again and again.
    #[test]
    fn owners_go_back_to_their_room_and_cooldowns_hold() {
        testing::reset();
        set_now(10_000);
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, Some("NOTICE"));
        bot.save(Room::new("R1", "SAM", HUB, 0));
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member("SAM", Some(HUB))),
        );
        hub_joined(&mut bot, &ctx(), "SAM", HUB);
        let calls = testing::calls();
        assert!(named(&calls, "channels.create").is_empty());
        assert_eq!(
            named(&calls, "voice_moderation.move_")[0].args,
            ["\"SAM\"", "\"R1\""]
        );

        bot.cooldowns.made("ANA", 10_000, 60_000);
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member("ANA", Some(HUB))),
        );
        hub_joined(&mut bot, &ctx(), "ANA", HUB);
        let calls = testing::calls();
        assert!(named(&calls, "channels.create").is_empty());
        assert!(named(&calls, "messages.send")[0].args[1].contains("1 minute"));
    }

    /// Bots never get rooms; a refused creation is said, and nothing is kept.
    #[test]
    fn bots_get_no_room_and_refusals_are_said() {
        testing::reset();
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, Some("NOTICE"));
        let mut b = member("B", Some(HUB));
        b.bot_id = Some("X".into());
        testing::answer("community.get_member", Ok::<_, HostError>(b));
        hub_joined(&mut bot, &ctx(), "B", HUB);
        assert!(named(&testing::calls(), "channels.create").is_empty());

        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member("SAM", Some(HUB))),
        );
        testing::answer(
            "channels.create",
            Err::<Channel, _>(host_error("FORBIDDEN")),
        );
        hub_joined(&mut bot, &ctx(), "SAM", HUB);
        let calls = testing::calls();
        assert!(named(&calls, "messages.send")[0].args[1].contains("Manage Channels"));
        assert!(bot.rooms().is_empty());
        assert!(
            bot.cooldowns.check("SAM", 0, 60_000).is_ok(),
            "a failure costs no cooldown"
        );
    }

    /// The last one out starts the grace; the room is deleted only when it comes due empty.
    #[test]
    fn an_empty_room_is_deleted_after_its_grace() {
        testing::reset();
        set_now(100_000);
        let memory = Memory::new();
        let (mut bot, armed) = with_hub(&memory, None);
        let mut room = Room::new("R1", "SAM", HUB, 0);
        room.join("SAM");
        bot.save(room);
        left(&mut bot, &ctx(), "R1", "SAM");
        assert_eq!(armed.borrow().find("~timers:empty:R1").unwrap().1, 30_000);
        // Someone came back before it came due: nothing is deleted.
        joined(&mut bot, &ctx(), "R1", "ANA");
        assert!(
            armed.borrow().find("~timers:empty:R1").is_none(),
            "the deletion is off"
        );
        delete_if_empty(&mut bot, &ctx(), "R1");
        assert!(named(&testing::calls(), "channels.delete").is_empty());
        left(&mut bot, &ctx(), "R1", "ANA");
        set_now(130_000);
        delete_if_empty(&mut bot, &ctx(), "R1");
        let calls = testing::calls();
        assert_eq!(named(&calls, "channels.delete")[0].args, ["\"R1\""]);
        assert!(bot.room("R1").is_none());
        assert!(memory.dump().iter().all(|(k, _)| k != "room:R1"));
    }

    /// The owner leaving hands the room to whoever stayed, with the overrides to match.
    #[test]
    fn the_room_passes_on_when_its_owner_leaves() {
        testing::reset();
        let memory = Memory::new();
        let (mut bot, armed) = with_hub(&memory, None);
        let mut room = Room::new("R1", "SAM", HUB, 0);
        room.join("SAM");
        room.join("ANA");
        bot.save(room);
        left(&mut bot, &ctx(), "R1", "SAM");
        let calls = testing::calls();
        let set = named(&calls, "channels.set_overrides");
        assert!(set[0].args[1].contains("Member(\"ANA\")"), "{:?}", set[0]);
        assert!(set[1].args[2].contains("Member(\"SAM\")"), "{:?}", set[1]);
        assert_eq!(bot.room("R1").unwrap().owner, "ANA");
        assert!(armed.borrow().find("~timers:empty:R1").is_none());
    }

    /// A full room is closed to `@everyone` and opens again; whoever squeezed past the limit
    /// is sent off.
    #[test]
    fn a_full_room_closes_and_reopens() {
        testing::reset();
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, None);
        let mut room = Room::new("R1", "SAM", HUB, 0);
        room.limit = Some(2);
        room.join("SAM");
        bot.save(room);
        joined(&mut bot, &ctx(), "R1", "ANA");
        let calls = testing::calls();
        let set = named(&calls, "channels.set_overrides");
        assert_eq!(set.len(), 1);
        assert!(
            set[0].args[0] == "\"R1\""
                && set[0].args[1].contains("Role(\"AAAAAAAAAAAAAAAAAAAAAA\")")
        );
        assert!(set[0].args[1].contains(&format!("deny: {}", Permissions::CONNECT.bits())));
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member("EVE", Some("R1"))),
        );
        joined(&mut bot, &ctx(), "R1", "EVE");
        let calls = testing::calls();
        assert_eq!(
            named(&calls, "voice_moderation.disconnect")[0].args,
            ["\"EVE\""]
        );
        assert!(!bot.room("R1").unwrap().has("EVE"));
        left(&mut bot, &ctx(), "R1", "ANA");
        let calls = testing::calls();
        let set = named(&calls, "channels.set_overrides");
        assert!(
            set[0].args[1].contains("deny: 0"),
            "it opens again: {:?}",
            set[0]
        );
    }

    /// A deletion the host refuses is tried again later; a room already gone is forgotten.
    #[test]
    fn refused_deletions_are_retried_and_vanished_rooms_forgotten() {
        testing::reset();
        set_now(0);
        let memory = Memory::new();
        let (mut bot, armed) = with_hub(&memory, None);
        bot.save(Room::new("R1", "SAM", HUB, 0));
        bot.save(Room::new("R2", "ANA", HUB, 0));
        testing::answer("channels.delete", Err::<(), _>(host_error("FORBIDDEN")));
        delete_if_empty(&mut bot, &ctx(), "R1");
        assert!(bot.room("R1").is_some());
        assert_eq!(armed.borrow().find("~timers:empty:R1").unwrap().1, RETRY_MS);
        testing::answer("channels.delete", Err::<(), _>(host_error("NOT_FOUND")));
        delete_if_empty(&mut bot, &ctx(), "R2");
        assert!(bot.room("R2").is_none());
    }
}
