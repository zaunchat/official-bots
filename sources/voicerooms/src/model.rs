//! The settings, a room, and their rules, with no host calls (so they are tested natively):
//! who is in a room and who owns it, when it is full, what `@everyone` may do in it, when an
//! empty room goes, how a room is named, and how often one member may make a room.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use zaun_bot::Permissions as P;
use zaun_bot::types::Id;

/// The most hubs a community sets.
pub const MAX_HUBS: usize = 10;
/// The most rooms at once: past it, joining a hub makes none.
pub const MAX_ROOMS: usize = 100;
/// The largest user limit (0 is none).
pub const MAX_LIMIT: u32 = 99;
/// The most members a room lists as invited or kicked.
pub const MAX_LISTED: usize = 50;
/// A channel name's longest, in characters.
pub const MAX_NAME: usize = 100;
/// The name template used when none is set.
pub const DEFAULT_TEMPLATE: &str = "{name}'s room";

/// Seconds an empty room stays before it is deleted: the default and the bounds.
pub const GRACE: (u32, u32, u32) = (30, 5, 3_600);
/// Seconds a room waits for its owner when they could not be moved into it.
pub const RESERVE: (u32, u32, u32) = (60, 15, 600);
/// Seconds between two rooms made for one member.
pub const COOLDOWN: (u32, u32, u32) = (60, 0, 3_600);

/// What the room's owner and invited members are let in with.
pub const MEMBER_ALLOW: P = P::VIEW_CHANNEL.union(P::CONNECT);
/// What the bot keeps for itself in every room it makes, so hiding or locking a room never
/// locks the bot out of managing it. The host lets a bot set its own override, with bits it
/// holds.
pub const BOT_ALLOW: P = P::VIEW_CHANNEL
    .union(P::CONNECT)
    .union(P::MANAGE_CHANNELS)
    .union(P::MANAGE_ROLES)
    .union(P::MOVE_MEMBERS);

/// A "join to create" voice channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hub {
    /// The voice channel members join.
    pub channel: Id,
    /// The category new rooms go in (`None`: the hub's own category, or none).
    pub category: Option<Id>,
    /// Its own name template, over the community's.
    pub template: Option<String>,
    /// The user limit new rooms start with.
    pub limit: Option<u32>,
}

/// How the bot runs in this community.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub hubs: Vec<Hub>,
    /// How rooms are named: `{name}` is the owner's display name.
    pub template: String,
    /// Seconds an empty room stays.
    pub grace_s: u32,
    /// Seconds a room waits for an owner the bot could not move.
    pub reserve_s: u32,
    /// Seconds between two rooms made for one member.
    pub cooldown_s: u32,
    /// A text channel to tell a member their room is ready when the bot can't move them.
    pub notice: Option<Id>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hubs: Vec::new(),
            template: DEFAULT_TEMPLATE.to_owned(),
            grace_s: GRACE.0,
            reserve_s: RESERVE.0,
            cooldown_s: COOLDOWN.0,
            notice: None,
        }
    }
}

impl Settings {
    /// Hub `channel`, if it is one.
    #[must_use]
    pub fn hub(&self, channel: &str) -> Option<&Hub> {
        self.hubs.iter().find(|h| h.channel == channel)
    }

    /// The template for rooms made from `hub`.
    #[must_use]
    pub fn template_for(&self, hub: &Hub) -> String {
        hub.template
            .clone()
            .unwrap_or_else(|| self.template.clone())
    }
}

/// A voice channel the bot made for a member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Room {
    /// The channel.
    pub channel: Id,
    /// Who controls it.
    pub owner: Id,
    /// The hub it was made from.
    pub hub: Id,
    /// When it was made (ms).
    pub created_at: u64,
    /// Who is in it, in the order they came.
    pub occupants: Vec<Id>,
    /// Until when an empty room waits for its owner (ms).
    pub reserved_until: u64,
    /// Nobody but the owner, invited members and the staff may join.
    pub locked: bool,
    /// Nobody but the owner, invited members and the staff may see it.
    pub hidden: bool,
    /// The most members in it (`None`: no limit).
    pub limit: Option<u32>,
    /// Members the owner let in.
    pub invited: Vec<Id>,
    /// Members the owner kept out.
    pub kicked: Vec<Id>,
    /// The `@everyone` bits the bot last denied there, so it writes only changes.
    pub denied: u64,
}

impl Default for Room {
    fn default() -> Self {
        Self::new("", "", "", 0)
    }
}

/// What a member leaving did to a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Left {
    /// The room has nobody left in it.
    pub empty: bool,
    /// The owner left and the room went to this member.
    pub new_owner: Option<Id>,
}

impl Room {
    /// A new room in `channel` for `owner`, made from `hub` at `now`.
    #[must_use]
    pub fn new(channel: &str, owner: &str, hub: &str, now: u64) -> Self {
        Self {
            channel: channel.to_owned(),
            owner: owner.to_owned(),
            hub: hub.to_owned(),
            created_at: now,
            occupants: Vec::new(),
            reserved_until: 0,
            locked: false,
            hidden: false,
            limit: None,
            invited: Vec::new(),
            kicked: Vec::new(),
            denied: 0,
        }
    }

    /// Whether `member` is in it.
    #[must_use]
    pub fn has(&self, member: &str) -> bool {
        self.occupants.iter().any(|m| m == member)
    }

    /// `member` came in; false when they were in already (an event handed over twice).
    pub fn join(&mut self, member: &str) -> bool {
        if self.has(member) {
            return false;
        }
        self.occupants.push(member.to_owned());
        if member == self.owner {
            self.reserved_until = 0;
        }
        true
    }

    /// `member` went out. When the owner leaves a room that still has someone in it, the room
    /// goes to whoever has been in it longest.
    pub fn leave(&mut self, member: &str) -> Option<Left> {
        let at = self.occupants.iter().position(|m| m == member)?;
        self.occupants.remove(at);
        let mut new_owner = None;
        if member == self.owner
            && let Some(next) = self.occupants.first().cloned()
        {
            self.set_owner(&next);
            new_owner = Some(next);
        }
        Some(Left {
            empty: self.occupants.is_empty(),
            new_owner,
        })
    }

    /// Gives the room to `member`: they are no longer kept out.
    pub fn set_owner(&mut self, member: &str) {
        self.owner = member.to_owned();
        self.kicked.retain(|m| m != member);
        self.invited.retain(|m| m != member);
    }

    /// Whether it is at its limit.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.limit
            .is_some_and(|l| self.occupants.len() >= usize::try_from(l).unwrap_or(usize::MAX))
    }

    /// Whether `member` may stay although the room is over its limit: its owner and those
    /// they invited.
    #[must_use]
    pub fn may_exceed(&self, member: &str) -> bool {
        member == self.owner || self.invited.iter().any(|m| m == member)
    }

    /// Whether it has more members than its limit.
    #[must_use]
    pub fn over_limit(&self) -> bool {
        self.limit
            .is_some_and(|l| self.occupants.len() > usize::try_from(l).unwrap_or(usize::MAX))
    }

    /// What `@everyone` is denied there now: seeing it when hidden, joining it when locked or
    /// full. A full room is closed the way a locked one is, and opens again when someone
    /// leaves.
    #[must_use]
    pub fn everyone_deny(&self) -> P {
        let mut deny = P::NONE;
        if self.hidden {
            deny |= P::VIEW_CHANNEL;
        }
        if self.locked || self.is_full() {
            deny |= P::CONNECT;
        }
        deny
    }

    /// Whether it may be deleted at `now`: nobody in it, and not waiting for its owner.
    #[must_use]
    pub const fn deletable(&self, now: u64) -> bool {
        self.occupants.is_empty() && now >= self.reserved_until
    }

    /// When an empty room goes: `grace_ms` from `now`, or once its reservation ends.
    #[must_use]
    pub fn delete_at(&self, now: u64, grace_ms: u64) -> u64 {
        now.saturating_add(grace_ms).max(self.reserved_until)
    }

    /// Adds `member` to the invited (and takes them off the kicked); false when the list is
    /// full.
    pub fn invite(&mut self, member: &str) -> bool {
        self.kicked.retain(|m| m != member);
        if self.invited.iter().any(|m| m == member) {
            return true;
        }
        if self.invited.len() >= MAX_LISTED {
            return false;
        }
        self.invited.push(member.to_owned());
        true
    }

    /// Adds `member` to the kicked (and takes them off the invited); false when the list is
    /// full.
    pub fn kick(&mut self, member: &str) -> bool {
        self.invited.retain(|m| m != member);
        if self.kicked.iter().any(|m| m == member) {
            return true;
        }
        if self.kicked.len() >= MAX_LISTED {
            return false;
        }
        self.kicked.push(member.to_owned());
        true
    }
}

/// A room's name from `template` and the owner's display name: `{name}` filled in, spaces
/// tidied, at most 100 characters; "Voice room" when nothing is left.
#[must_use]
pub fn room_name(template: &str, display_name: &str) -> String {
    let filled = zaun_bot::text::fill(template, &[("name", display_name.trim())]);
    clean_name(&filled).unwrap_or_else(|| "Voice room".to_owned())
}

/// A name a member typed, tidied: runs of spaces made one, control characters dropped, at most
/// 100 characters. `None` when nothing is left.
#[must_use]
pub fn clean_name(text: &str) -> Option<String> {
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect();
    let joined = words.join(" ");
    if joined.is_empty() {
        return None;
    }
    Some(joined.chars().take(MAX_NAME).collect())
}

/// When each member last had a room made, so nobody makes one again and again. Kept in memory:
/// a restart forgets it, which costs at most one extra room.
#[derive(Debug, Default)]
pub struct Cooldowns {
    last: HashMap<Id, u64>,
}

impl Cooldowns {
    /// Whether `member` may have a room made at `now`; the milliseconds to wait when not.
    ///
    /// # Errors
    /// The wait left, in ms.
    pub fn check(&self, member: &str, now: u64, cooldown_ms: u64) -> Result<(), u64> {
        match self.last.get(member) {
            Some(last) if now < last.saturating_add(cooldown_ms) => {
                Err(last.saturating_add(cooldown_ms) - now)
            }
            _ => Ok(()),
        }
    }

    /// A room was made for `member` at `now`; entries older than `cooldown_ms` are dropped.
    pub fn made(&mut self, member: &str, now: u64, cooldown_ms: u64) {
        self.last.retain(|_, t| t.saturating_add(cooldown_ms) > now);
        self.last.insert(member.to_owned(), now);
    }
}

/// A number of seconds within `(default, min, max)`.
#[must_use]
pub fn seconds(value: Option<i64>, bounds: (u32, u32, u32)) -> u32 {
    value.map_or(bounds.0, |v| {
        u32::try_from(v.max(0))
            .unwrap_or(u32::MAX)
            .clamp(bounds.1, bounds.2)
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn names_come_from_the_template() {
        assert_eq!(room_name(DEFAULT_TEMPLATE, "Sam"), "Sam's room");
        assert_eq!(room_name("🔊 {name}", "  Ana  "), "🔊 Ana");
        assert_eq!(room_name("{name}", "   "), "Voice room");
        assert_eq!(room_name("Room", "Sam"), "Room");
        let long = room_name("{name}", &"x".repeat(300));
        assert_eq!(long.chars().count(), MAX_NAME);
        assert_eq!(clean_name("  a \n\t b  ").as_deref(), Some("a b"));
        assert_eq!(clean_name("\u{7}"), None);
    }

    #[test]
    fn joining_twice_counts_once_and_the_owner_ends_the_wait() {
        let mut r = Room::new("V", "OWN", "HUB", 0);
        r.reserved_until = 60_000;
        assert!(r.join("A"));
        assert!(!r.join("A"), "an event handed over again changes nothing");
        assert_eq!(r.reserved_until, 60_000);
        assert!(r.join("OWN"));
        assert_eq!(r.reserved_until, 0);
        assert_eq!(r.occupants, ["A", "OWN"]);
    }

    #[test]
    fn the_owner_leaving_hands_the_room_on() {
        let mut r = Room::new("V", "OWN", "HUB", 0);
        r.join("OWN");
        r.join("A");
        r.join("B");
        r.kicked.push("A".into());
        let left = r.leave("OWN").unwrap();
        assert_eq!(left.new_owner.as_deref(), Some("A"));
        assert!(!left.empty);
        assert_eq!(r.owner, "A");
        assert!(r.kicked.is_empty(), "the new owner is never kept out");
        assert_eq!(r.leave("B").unwrap().new_owner, None);
        let last = r.leave("A").unwrap();
        assert!(last.empty);
        assert_eq!(last.new_owner, None);
        assert_eq!(r.owner, "A", "an empty room keeps its last owner");
        assert!(
            r.leave("A").is_none(),
            "a leave handed over again changes nothing"
        );
    }

    #[test]
    fn a_full_room_is_closed_like_a_locked_one() {
        let mut r = Room::new("V", "OWN", "HUB", 0);
        assert_eq!(r.everyone_deny(), P::NONE);
        r.limit = Some(2);
        r.join("OWN");
        assert!(!r.is_full());
        r.join("A");
        assert!(r.is_full());
        assert_eq!(r.everyone_deny(), P::CONNECT);
        assert!(!r.over_limit());
        r.join("B");
        assert!(r.over_limit());
        assert!(r.may_exceed("OWN") && !r.may_exceed("B"));
        r.invite("B");
        assert!(r.may_exceed("B"));
        r.leave("B");
        r.leave("A");
        assert_eq!(
            r.everyone_deny(),
            P::NONE,
            "it opens again when someone leaves"
        );
        r.hidden = true;
        r.locked = true;
        assert_eq!(r.everyone_deny(), P::VIEW_CHANNEL | P::CONNECT);
    }

    #[test]
    fn an_empty_room_waits_for_its_grace_and_its_owner() {
        let mut r = Room::new("V", "OWN", "HUB", 0);
        r.reserved_until = 50_000;
        assert!(!r.deletable(10_000));
        assert!(r.deletable(50_000));
        assert_eq!(r.delete_at(10_000, 30_000), 50_000);
        assert_eq!(r.delete_at(40_000, 30_000), 70_000);
        r.join("A");
        assert!(!r.deletable(99_000));
    }

    #[test]
    fn invited_and_kicked_exclude_each_other() {
        let mut r = Room::new("V", "OWN", "HUB", 0);
        assert!(r.invite("A"));
        assert!(r.kick("A"));
        assert!(r.invited.is_empty() && r.kicked == ["A"]);
        assert!(r.invite("A"));
        assert!(r.kicked.is_empty() && r.invited == ["A"]);
        for i in 0..MAX_LISTED {
            r.kick(&format!("K{i}"));
        }
        assert!(!r.kick("ONE-TOO-MANY"));
        r.set_owner("K1");
        assert!(!r.kicked.contains(&"K1".to_owned()));
    }

    #[test]
    fn cooldowns_keep_members_from_making_rooms_too_often() {
        let mut c = Cooldowns::default();
        assert_eq!(c.check("A", 0, 60_000), Ok(()));
        c.made("A", 1_000, 60_000);
        assert_eq!(c.check("A", 31_000, 60_000), Err(30_000));
        assert_eq!(c.check("B", 31_000, 60_000), Ok(()));
        assert_eq!(c.check("A", 61_000, 60_000), Ok(()));
        assert_eq!(c.check("A", 2_000, 0), Ok(()), "no cooldown");
        c.made("B", 200_000, 60_000);
        assert!(!c.last.contains_key("A"), "old entries are dropped");
    }

    #[test]
    fn seconds_stay_within_bounds() {
        assert_eq!(seconds(None, GRACE), 30);
        assert_eq!(seconds(Some(1), GRACE), 5);
        assert_eq!(seconds(Some(-5), COOLDOWN), 0);
        assert_eq!(seconds(Some(99_999), RESERVE), 600);
        assert_eq!(seconds(Some(120), GRACE), 120);
    }

    #[test]
    fn rooms_stored_before_fields_were_added_still_read() {
        let r: Room = serde_json::from_str(r#"{"channel":"V","owner":"O","hub":"H"}"#).unwrap();
        assert_eq!(r.channel, "V");
        assert!(r.occupants.is_empty() && r.limit.is_none());
        let s: Settings = serde_json::from_str(r#"{"hubs":[]}"#).unwrap();
        assert_eq!(s.template, DEFAULT_TEMPLATE);
    }
}
