//! What a room's owner can do to it, whether they typed `/room …` or pressed a panel button:
//! rename it, set its user limit, lock or unlock it, hide or show it, invite or kick a member,
//! and hand it to someone in it. A member in a room whose owner has left can claim it. Each
//! action answers with a sentence for the member; host refusals become plain words.

use zaun_bot::prelude::*;

use crate::model::{self, MAX_LIMIT, Room};
use crate::rooms::{self, clear, keep_out, let_in, sync_everyone};
use crate::standing::{Reach, Standing};
use crate::{VoiceRooms, text};

/// One thing an owner does to their room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Rename(String),
    /// `None` (or 0) takes the limit off.
    Limit(Option<u32>),
    Lock,
    Unlock,
    Hide,
    Show,
    Invite(Id),
    Kick(Id),
    Transfer(Id),
}

/// The room `member` may act on: the one they own.
///
/// # Errors
/// What to tell them when they own none.
pub fn own_room(bot: &mut VoiceRooms, member: &str) -> Result<Room, String> {
    bot.owned_by(member).ok_or_else(|| {
        let hubs: Vec<String> = bot
            .db
            .settings()
            .hubs
            .iter()
            .map(|h| zaun_bot::mention::channel(&h.channel))
            .collect();
        text::no_room(&hubs)
    })
}

/// A host refusal as words.
fn refused(e: &HostError) -> String {
    text::refused(&e.code)
}

/// Does `action` on `room` for its owner `by`; the sentence to answer with.
///
/// # Errors
/// What to tell the owner when it can't be done.
pub fn run(
    bot: &mut VoiceRooms,
    ctx: &Context,
    by: &str,
    mut room: Room,
    action: Action,
) -> Result<String, String> {
    if room.owner != by {
        return Err(text::not_owner(&room.owner));
    }
    let said = match action {
        Action::Rename(name) => {
            let name = model::clean_name(&name).ok_or_else(|| text::empty_name().to_owned())?;
            ctx.channel(room.channel.as_str())
                .edit(&ChannelEdit::new().name(name.clone()))
                .map_err(|e| refused(&e))?;
            text::renamed(&name)
        }
        Action::Limit(limit) => {
            let limit = limit.filter(|n| *n > 0).map(|n| n.min(MAX_LIMIT));
            room.limit = limit;
            sync_everyone(&mut room).map_err(|e| refused(&e))?;
            text::limit_set(limit)
        }
        Action::Lock | Action::Unlock => {
            room.locked = action == Action::Lock;
            sync_everyone(&mut room).map_err(|e| refused(&e))?;
            let mut said = text::locked(room.locked);
            if room.locked {
                said.push_str(shut_out(ctx, &room));
            }
            said
        }
        Action::Hide | Action::Show => {
            room.hidden = action == Action::Hide;
            sync_everyone(&mut room).map_err(|e| refused(&e))?;
            let mut said = text::hidden(room.hidden);
            if room.hidden {
                said.push_str(shut_out(ctx, &room));
            }
            said
        }
        Action::Invite(member) => invite(ctx, &mut room, &member)?,
        Action::Kick(member) => kick(ctx, &mut room, &member)?,
        Action::Transfer(member) => {
            if member == room.owner {
                return Err(text::already_yours().to_owned());
            }
            if !room.has(&member) {
                return Err(text::transfer_not_here(&member));
            }
            let old = room.owner.clone();
            room.set_owner(&member);
            rooms::handed_over(ctx, &room, &old, &member);
            text::transferred(&member)
        }
    };
    bot.save(room);
    Ok(said)
}

/// A warning when `room`, now closed to `@everyone`, keeps its owner out: an owner the bot
/// can't give an override (their role is above its own) whose roles alone don't let them in.
fn shut_out(ctx: &Context, room: &Room) -> &'static str {
    let reach = Standing::read(ctx).reach_id(ctx, &room.owner);
    if reach != Reach::Above {
        return "";
    }
    let needed = if room.hidden {
        model::MEMBER_ALLOW
    } else {
        Permissions::CONNECT
    };
    match ctx
        .channel(room.channel.as_str())
        .permissions_for(&room.owner)
    {
        Ok(p) if !p.contains(needed) => text::shut_out_warning(),
        _ => "",
    }
}

fn invite(ctx: &Context, room: &mut Room, member: &str) -> Result<String, String> {
    if member == room.owner {
        return Err(text::already_yours().to_owned());
    }
    if ctx.is_me(member) {
        return Ok(text::invited(member));
    }
    if !room.invite(member) {
        return Err(text::list_full());
    }
    // Out of the bot's reach: noted, no override (the host would refuse it).
    if !Standing::read(ctx).reach_id(ctx, member).acts() {
        return Ok(text::invited_above(member));
    }
    match let_in(&room.channel, member) {
        Ok(()) => Ok(text::invited(member)),
        // Above the bot: no override, but their own roles decide, and they rank above.
        Err(e) if e.code == "FORBIDDEN" => Ok(text::invited_above(member)),
        Err(e) => Err(refused(&e)),
    }
}

fn kick(ctx: &Context, room: &mut Room, member: &str) -> Result<String, String> {
    if member == room.owner {
        return Err(text::not_yourself().to_owned());
    }
    if ctx.is_me(member) {
        return Err(text::not_me().to_owned());
    }
    match Standing::read(ctx).reach_id(ctx, member) {
        Reach::Owner => return Err(text::kick_owner().to_owned()),
        Reach::Above => return Err(text::kick_above(member)),
        Reach::Yes | Reach::Unknown => {}
    }
    if !room.kick(member) {
        return Err(text::list_full());
    }
    if let Err(e) = keep_out(&room.channel, member) {
        room.kicked.retain(|m| m != member);
        return Err(if e.code == "FORBIDDEN" {
            text::kick_above(member)
        } else {
            refused(&e)
        });
    }
    if room.has(member) {
        // The member cache: the reach check above has just read them.
        let gone = ctx
            .members()
            .fetch(member)
            .and_then(|m| m.voice().disconnect());
        if gone.is_ok() {
            room.leave(member);
        }
    }
    Ok(text::kicked(member))
}

/// `member` claims the room they are in, whose owner is not in it.
///
/// # Errors
/// What to tell them when they can't.
pub fn claim(
    bot: &mut VoiceRooms,
    ctx: &Context,
    member: &str,
    in_channel: Option<&str>,
) -> Result<String, String> {
    let mut room = in_channel
        .and_then(|c| bot.room(c))
        .ok_or_else(|| text::claim_not_in_room().to_owned())?;
    if room.owner == member {
        return Err(text::already_yours().to_owned());
    }
    if room.has(&room.owner) {
        return Err(text::owner_still_here(&room.owner));
    }
    if bot.owned_by(member).is_some() {
        return Err(text::one_room_each().to_owned());
    }
    // The member is in it (the host says so), even if the bot missed their join.
    room.join(member);
    let old = room.owner.clone();
    room.set_owner(member);
    rooms::handed_over(ctx, &room, &old, member);
    bot.save(room);
    Ok(text::claimed().to_owned())
}

/// A limit a member typed (0 is none), clamped.
#[must_use]
pub fn limit_of(value: Option<i64>) -> Option<u32> {
    value
        .and_then(|v| u32::try_from(v.max(0)).ok())
        .filter(|n| *n > 0)
        .map(|n| n.min(MAX_LIMIT))
}

/// Undoes `member`'s own override when they are neither invited nor kicked any more.
pub fn tidy(room: &Room, member: &str) {
    if room.owner != member
        && !room.invited.iter().any(|m| m == member)
        && !room.kicked.iter().any(|m| m == member)
    {
        let _ = clear(&room.channel, member);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::kv::Memory;
    use zaun_bot::testing;

    use super::*;
    use crate::testkit::*;

    fn owned() -> (VoiceRooms, Room) {
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, None);
        let mut room = Room::new("R1", "SAM", HUB, 0);
        room.join("SAM");
        room.join("ANA");
        bot.save(room.clone());
        (bot, room)
    }

    #[test]
    fn only_the_owner_acts() {
        testing::reset();
        let (mut bot, room) = owned();
        let err = run(&mut bot, &ctx(), "ANA", room, Action::Lock).unwrap_err();
        assert!(err.contains("<@SAM>"), "{err}");
        assert!(testing::calls().is_empty());
        let err = own_room(&mut bot, "NOBODY").unwrap_err();
        assert!(err.contains("<#HUB>"), "{err}");
    }

    #[test]
    fn lock_hide_and_limit_set_everyone_and_are_kept() {
        testing::reset();
        let (mut bot, room) = owned();
        run(&mut bot, &ctx(), "SAM", room, Action::Lock).unwrap();
        let room = bot.room("R1").unwrap();
        assert!(room.locked);
        assert_eq!(room.denied, Permissions::CONNECT.bits());
        run(&mut bot, &ctx(), "SAM", room, Action::Hide).unwrap();
        let room = bot.room("R1").unwrap();
        assert_eq!(
            room.denied,
            (Permissions::CONNECT | Permissions::VIEW_CHANNEL).bits()
        );
        run(&mut bot, &ctx(), "SAM", room, Action::Unlock).unwrap();
        let room = bot.room("R1").unwrap();
        run(&mut bot, &ctx(), "SAM", room, Action::Show).unwrap();
        let calls = testing::calls();
        let set = named(&calls, "channels.set_overrides");
        assert_eq!(set.len(), 4);
        assert!(set[3].args[1].contains("deny: 0"));
        // A limit of 2 with two inside closes it; 0 takes it off.
        let room = bot.room("R1").unwrap();
        let said = run(&mut bot, &ctx(), "SAM", room, Action::Limit(Some(2))).unwrap();
        assert!(said.contains('2'), "{said}");
        assert_eq!(bot.room("R1").unwrap().denied, Permissions::CONNECT.bits());
        let room = bot.room("R1").unwrap();
        run(&mut bot, &ctx(), "SAM", room, Action::Limit(Some(0))).unwrap();
        assert_eq!(bot.room("R1").unwrap().limit, None);
        assert_eq!(limit_of(Some(500)), Some(MAX_LIMIT));
        assert_eq!(limit_of(Some(-3)), None);
    }

    #[test]
    fn a_refused_lock_is_said_and_not_kept() {
        testing::reset();
        let (mut bot, room) = owned();
        testing::answer(
            "channels.set_overrides",
            Err::<(), _>(host_error("FORBIDDEN")),
        );
        let err = run(&mut bot, &ctx(), "SAM", room, Action::Lock).unwrap_err();
        assert!(err.contains("Manage Roles"), "{err}");
        assert!(!bot.room("R1").unwrap().locked);
    }

    #[test]
    fn rename_tidies_the_name() {
        testing::reset();
        let (mut bot, room) = owned();
        testing::answer(
            "channels.edit",
            Ok::<_, HostError>(channel("R1", "voice", None)),
        );
        run(
            &mut bot,
            &ctx(),
            "SAM",
            room.clone(),
            Action::Rename("  Chill   zone ".into()),
        )
        .unwrap();
        let calls = testing::calls();
        assert!(named(&calls, "channels.edit")[0].args[1].contains("Some(\"Chill zone\")"));
        assert!(run(&mut bot, &ctx(), "SAM", room, Action::Rename("  ".into())).is_err());
    }

    #[test]
    fn kicking_keeps_out_and_sends_off() {
        testing::reset();
        let (mut bot, room) = owned();
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member("ANA", Some("R1"))),
        );
        let said = run(&mut bot, &ctx(), "SAM", room, Action::Kick("ANA".into())).unwrap();
        assert!(said.contains("<@ANA>"));
        let calls = testing::calls();
        let set = named(&calls, "channels.set_overrides");
        assert!(set[0].args[1].contains("Member(\"ANA\")"));
        assert!(set[0].args[1].contains(&format!("deny: {}", Permissions::CONNECT.bits())));
        assert_eq!(
            named(&calls, "voice_moderation.disconnect")[0].args,
            ["\"ANA\""]
        );
        let room = bot.room("R1").unwrap();
        assert!(room.kicked == ["ANA"] && !room.has("ANA"));
        // Not the owner themself, not the bot.
        assert!(
            run(
                &mut bot,
                &ctx(),
                "SAM",
                room.clone(),
                Action::Kick("SAM".into())
            )
            .is_err()
        );
        assert!(run(&mut bot, &ctx(), "SAM", room, Action::Kick(ME.into())).is_err());
    }

    #[test]
    fn members_above_the_bot_cannot_be_kicked_but_can_be_invited() {
        testing::reset();
        let (mut bot, room) = owned();
        testing::answer(
            "channels.set_overrides",
            Err::<(), _>(host_error("FORBIDDEN")),
        );
        let err = run(
            &mut bot,
            &ctx(),
            "SAM",
            room.clone(),
            Action::Kick("ADMIN".into()),
        )
        .unwrap_err();
        assert!(err.contains("above mine"), "{err}");
        assert!(bot.room("R1").unwrap().kicked.is_empty());
        testing::answer(
            "channels.set_overrides",
            Err::<(), _>(host_error("FORBIDDEN")),
        );
        let said = run(
            &mut bot,
            &ctx(),
            "SAM",
            room,
            Action::Invite("ADMIN".into()),
        )
        .unwrap();
        assert!(said.contains("<@ADMIN>"), "{said}");
        assert_eq!(bot.room("R1").unwrap().invited, ["ADMIN"]);
    }

    /// The community owner runs their room with `/room` like anyone: nothing needs an override
    /// on them, and none is tried (handing it over leaves theirs alone; kicking them is said).
    #[test]
    fn the_owner_runs_their_room_without_overrides_on_them() {
        testing::reset();
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, None);
        let mut room = Room::new("R1", OWNER, HUB, 0);
        room.join(OWNER);
        room.join("ANA");
        bot.save(room.clone());
        standing(5);
        run(&mut bot, &ctx(), OWNER, room, Action::Lock).unwrap();
        let calls = testing::calls();
        let set = named(&calls, "channels.set_overrides");
        assert_eq!(set.len(), 1, "only @everyone's: {set:?}");
        assert!(!set[0].args[1].contains("OWNER"));
        // Someone else's room: kicking the owner out of it is refused before any call.
        let mut other = Room::new("R2", "SAM", HUB, 0);
        other.join("SAM");
        bot.save(other.clone());
        standing(5);
        let err = run(&mut bot, &ctx(), "SAM", other, Action::Kick(OWNER.into())).unwrap_err();
        assert!(err.contains("community owner"), "{err}");
        assert!(named(&testing::calls(), "channels.set_overrides").is_empty());
        // Handed over: the new owner let in, the old one's (none) left alone.
        let room = bot.room("R1").unwrap();
        standing(5);
        testing::answer(
            "community.get_member",
            Ok::<_, HostError>(member("ANA", Some("R1"))),
        );
        run(
            &mut bot,
            &ctx(),
            OWNER,
            room,
            Action::Transfer("ANA".into()),
        )
        .unwrap();
        let calls = testing::calls();
        let set = named(&calls, "channels.set_overrides");
        assert_eq!(set.len(), 1, "{set:?}");
        assert!(set[0].args[1].contains("Member(\"ANA\")"));
        assert_eq!(bot.room("R1").unwrap().owner, "ANA");
    }

    #[test]
    fn handing_over_needs_someone_in_the_room() {
        testing::reset();
        let (mut bot, room) = owned();
        assert!(
            run(
                &mut bot,
                &ctx(),
                "SAM",
                room.clone(),
                Action::Transfer("EVE".into())
            )
            .is_err()
        );
        run(
            &mut bot,
            &ctx(),
            "SAM",
            room,
            Action::Transfer("ANA".into()),
        )
        .unwrap();
        assert_eq!(bot.room("R1").unwrap().owner, "ANA");
        let calls = testing::calls();
        let set = named(&calls, "channels.set_overrides");
        assert!(set[0].args[1].contains("Member(\"ANA\")"));
        assert!(set[1].args[2].contains("Member(\"SAM\")"));
    }

    #[test]
    fn a_room_without_its_owner_can_be_claimed() {
        testing::reset();
        let (mut bot, mut room) = owned();
        assert!(
            claim(&mut bot, &ctx(), "ANA", Some("R1")).is_err(),
            "SAM is still there"
        );
        room.leave("SAM");
        room.owner = "SAM".into();
        bot.save(room);
        assert!(claim(&mut bot, &ctx(), "ANA", None).is_err());
        claim(&mut bot, &ctx(), "ANA", Some("R1")).unwrap();
        assert_eq!(bot.room("R1").unwrap().owner, "ANA");
        assert!(
            claim(&mut bot, &ctx(), "ANA", Some("R1")).is_err(),
            "already theirs"
        );
    }
}
