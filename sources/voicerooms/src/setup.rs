//! The setup check: whether the bot holds what each hub needs, read from the host, and in
//! words where something is missing and why. `/voicerooms hub-add` and `/voicerooms status`
//! show it.
//!
//! What the host asks (zaun-community's engine, checked against it):
//!
//! - making a room: Manage Channels community-wide and in the category; its initial override
//!   for the bot needs View Channel and Manage Roles in the room-to-be, and may only allow
//!   bits the bot holds there ([`BOT_ALLOW`]), so Connect and Move Members too;
//! - moving a member out of the hub: View Channel and Move Members in the hub (and in the
//!   room, which the bot's own override gives it);
//! - a notice: View Channel and Send Messages in the notice channel.
//!
//! The host computes the bot's permissions in each channel (`member.permissions`). A category
//! carries no voice bits of its own, so Connect and Move Members in a room-to-be are worked
//! out here the way the host does: the bot's community permissions, then the category's
//! overrides for `@everyone`, for the bot's roles and for the bot itself, denies before allows.

use zaun_bot::channel_admin::channels;
use zaun_bot::permissions::EVERYONE_ROLE_ID;
use zaun_bot::prelude::*;
use zaun_bot::types::{OverrideTarget, PermissionOverride, Role};

use crate::model::{BOT_ALLOW, Hub};
use crate::standing::Standing;

/// Where a permission is needed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Community-wide.
    Community,
    /// In a channel (a hub, a category, the notice channel).
    Channel(Id),
}

/// Whom an override that denies the bot a permission is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Everyone,
    /// One of the bot's roles.
    Role(Id),
    /// The bot itself.
    Me,
}

impl Target {
    fn of(t: &OverrideTarget) -> Self {
        match t {
            OverrideTarget::Role(r) if r == EVERYONE_ROLE_ID => Self::Everyone,
            OverrideTarget::Role(r) => Self::Role(r.clone()),
            OverrideTarget::Member(_) => Self::Me,
        }
    }
}

/// Why the bot lacks a permission somewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// None of its roles grant it, and no override there allows it.
    Roles,
    /// An override there denies it.
    Override(Target),
    /// It is lost with View Channel, which the bot lacks there.
    NeedsView,
    /// A voice permission, lost with Connect, which the bot lacks there.
    NeedsConnect,
    /// The bot cannot see the channel at all.
    CantSee,
    /// The host would not say (its code).
    Unread(String),
    /// The host says it is missing, for a reason not shown here (a timeout or a lockdown).
    Other,
}

/// Permissions missing at one place, for one reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub bits: Permissions,
    pub place: Place,
    pub why: Why,
}

/// What the check found.
#[derive(Debug, Clone, Default)]
pub struct Report {
    /// What is missing; empty when all is set.
    pub problems: Vec<Problem>,
    /// The bot's place in the hierarchy.
    pub standing: Standing,
    /// The roles at or above the bot's top role that people hold, highest first: their
    /// members are out of its reach.
    pub above: Vec<Role>,
    /// Whether a notice channel is set.
    pub notice: bool,
}

/// What rooms need where they are made (a category, or the community for top-level rooms).
const ROOMS_NEED: Permissions = BOT_ALLOW;
/// The bits a category itself carries: the rest of [`ROOMS_NEED`] is worked out.
const CATEGORY_BITS: Permissions = Permissions::VIEW_CHANNEL
    .union(Permissions::MANAGE_CHANNELS)
    .union(Permissions::MANAGE_ROLES);
/// What the hub needs: the bot moves members out of it.
const HUB_NEED: Permissions = Permissions::VIEW_CHANNEL.union(Permissions::MOVE_MEMBERS);
/// What the notice channel needs.
const NOTICE_NEED: Permissions = Permissions::VIEW_CHANNEL.union(Permissions::SEND_MESSAGES);

/// The voice bits that need Connect (the host drops them without it).
const VOICE_AFTER_CONNECT: Permissions = Permissions::SPEAK
    .union(Permissions::STREAM)
    .union(Permissions::VIDEO)
    .union(Permissions::MUTE_MEMBERS)
    .union(Permissions::DEAFEN_MEMBERS)
    .union(Permissions::MOVE_MEMBERS);

/// What the bot holds after `overrides` over its community permissions `base`, as the host
/// layers them (`@everyone`, then the bot's roles, then the bot itself; each layer's denies,
/// then its allows), and for each missing bit of `wanted`, why. Pure.
#[must_use]
pub fn trace(
    base: Permissions,
    overrides: &[PermissionOverride],
    me: &str,
    my_roles: &[Id],
    wanted: Permissions,
) -> Vec<(Permissions, Why)> {
    if base.contains(Permissions::ADMINISTRATOR) {
        return Vec::new();
    }
    let layers: [&dyn Fn(&OverrideTarget) -> bool; 3] = [
        &|t| matches!(t, OverrideTarget::Role(r) if r == EVERYONE_ROLE_ID),
        &|t| matches!(t, OverrideTarget::Role(r) if r != EVERYONE_ROLE_ID && my_roles.contains(r)),
        &|t| matches!(t, OverrideTarget::Member(m) if m == me),
    ];
    // Each bit: held or not, and the cause when not.
    let one = |bit: Permissions| -> (bool, Option<Why>) {
        let mut held = base.contains(bit);
        let mut cause = (!held).then_some(Why::Roles);
        for layer in &layers {
            let mine = overrides.iter().filter(|o| layer(&o.target));
            let mut allowed = false;
            for o in mine {
                if Permissions::from_bits(o.deny).contains(bit) && held {
                    held = false;
                    cause = Some(Why::Override(Target::of(&o.target)));
                }
                allowed |= Permissions::from_bits(o.allow).contains(bit);
            }
            if allowed {
                held = true;
                cause = None;
            }
        }
        (held, cause)
    };
    let view = one(Permissions::VIEW_CHANNEL).0;
    let connect = one(Permissions::CONNECT).0;
    let mut out: Vec<(Permissions, Why)> = Vec::new();
    for (_, bit) in wanted.iter() {
        let (held, cause) = one(bit);
        let why = if !held {
            cause.unwrap_or(Why::Other)
        } else if bit != Permissions::VIEW_CHANNEL && !view {
            Why::NeedsView
        } else if VOICE_AFTER_CONNECT.contains(bit) && !connect {
            Why::NeedsConnect
        } else {
            continue;
        };
        match out.iter_mut().find(|(_, w)| *w == why) {
            Some((bits, _)) => bits.insert(bit),
            None => out.push((bit, why)),
        }
    }
    out
}

/// The overrides in effect in `channel`: its own, or its category's while it has none (it
/// follows its category then).
fn effective_overrides(ctx: &Context, channel: &str) -> Vec<PermissionOverride> {
    let own = channels::overrides(channel).unwrap_or_default();
    if !own.is_empty() {
        return own;
    }
    ctx.community()
        .channels()
        .fetch(channel)
        .ok()
        .and_then(|c| c.parent_id)
        .and_then(|p| channels::overrides(&p).ok())
        .unwrap_or_default()
}

/// What the bot needs and lacks: reads the host, explains.
struct Checker<'a> {
    ctx: &'a Context,
    me: Option<Member>,
    base: Result<Permissions, String>,
    standing: &'a Standing,
    problems: Vec<Problem>,
}

impl<'a> Checker<'a> {
    fn new(ctx: &'a Context, standing: &'a Standing) -> Self {
        let me = ctx
            .me()
            .and_then(|r| ctx.members().fetch(&r.member_id).ok());
        let base = match &me {
            Some(m) => m.permissions_in(None).map_err(|e| e.code),
            None => Err("NOT_FOUND".to_owned()),
        };
        Self {
            ctx,
            me,
            base,
            standing,
            problems: Vec::new(),
        }
    }

    fn add(&mut self, bits: Permissions, place: Place, why: Why) {
        if bits.is_empty() {
            return;
        }
        match self
            .problems
            .iter_mut()
            .find(|p| p.place == place && p.why == why)
        {
            Some(p) => p.bits.insert(bits),
            None => self.problems.push(Problem { bits, place, why }),
        }
    }

    fn me_id(&self) -> String {
        self.ctx
            .me()
            .map(|r| r.member_id.clone())
            .unwrap_or_default()
    }

    /// Community-wide: `need` from the bot's community permissions.
    fn community(&mut self, need: Permissions) {
        match self.base.clone() {
            Ok(base) => self.add(base.missing(need), Place::Community, Why::Roles),
            Err(code) => self.add(need, Place::Community, Why::Unread(code)),
        }
    }

    /// In `channel`: `need` from the host's answer, explained by its overrides.
    fn channel(&mut self, channel: &str, need: Permissions) {
        let place = Place::Channel(channel.to_owned());
        let held = match &self.me {
            Some(m) => m.permissions_in(Some(channel)).map_err(|e| e.code),
            None => Err("NOT_FOUND".to_owned()),
        };
        let missing = match held {
            Ok(held) => held.missing(need),
            // NOT_FOUND: the bot cannot see it.
            Err(code) if code == "NOT_FOUND" && self.me.is_some() => {
                self.add(need, place, Why::CantSee);
                return;
            }
            Err(code) => {
                self.add(need, place, Why::Unread(code));
                return;
            }
        };
        if missing.is_empty() {
            return;
        }
        self.explain(channel, missing);
    }

    /// Says why each of `missing` is missing in `channel`.
    fn explain(&mut self, channel: &str, missing: Permissions) {
        let place = Place::Channel(channel.to_owned());
        let Ok(base) = self.base.clone() else {
            self.add(missing, place, Why::Other);
            return;
        };
        let overrides = effective_overrides(self.ctx, channel);
        let traced = trace(
            base,
            &overrides,
            &self.me_id(),
            &self.standing.mine,
            missing,
        );
        let mut said = Permissions::NONE;
        for (bits, why) in traced {
            said.insert(bits);
            self.add(bits, place.clone(), why);
        }
        self.add(missing.difference(said), place, Why::Other);
    }

    /// Where rooms are made: the category (its own bits from the host, the voice bits worked
    /// out over its overrides), or the community.
    fn rooms_in(&mut self, category: Option<&str>) {
        let Some(category) = category else {
            self.community(ROOMS_NEED);
            return;
        };
        self.channel(category, CATEGORY_BITS);
        let place = Place::Channel(category.to_owned());
        if self
            .problems
            .iter()
            .any(|p| p.place == place && p.why == Why::CantSee)
        {
            return;
        }
        match self.base.clone() {
            Ok(base) => {
                let overrides = channels::overrides(category).unwrap_or_default();
                let voice = ROOMS_NEED.difference(CATEGORY_BITS);
                for (bits, why) in
                    trace(base, &overrides, &self.me_id(), &self.standing.mine, voice)
                {
                    // View Channel is checked by the host above.
                    if why != Why::NeedsView {
                        self.add(bits, place.clone(), why);
                    }
                }
            }
            Err(code) => self.add(
                ROOMS_NEED.difference(CATEGORY_BITS),
                place,
                Why::Unread(code),
            ),
        }
    }
}

/// The category `hub`'s rooms go in: its own, or the hub's.
#[must_use]
pub fn category_of(ctx: &Context, hub: &Hub) -> Option<Id> {
    hub.category.clone().or_else(|| {
        ctx.community()
            .channels()
            .fetch(&hub.channel)
            .ok()
            .and_then(|c| c.parent_id)
    })
}

/// Checks `hubs` (and the notice channel, when set).
#[must_use]
pub fn check(ctx: &Context, hubs: &[Hub], notice: Option<&str>) -> Report {
    let standing = Standing::read(ctx);
    let problems = {
        let mut c = Checker::new(ctx, &standing);
        c.community(Permissions::MANAGE_CHANNELS);
        let mut seen: Vec<Option<Id>> = Vec::new();
        for hub in hubs {
            c.channel(&hub.channel, HUB_NEED);
            let category = category_of(ctx, hub);
            if !seen.contains(&category) {
                c.rooms_in(category.as_deref());
                seen.push(category);
            }
        }
        if let Some(n) = notice {
            c.channel(n, NOTICE_NEED);
        }
        c.problems
    };
    let above = held_above(ctx, &standing);
    Report {
        problems,
        standing,
        above,
        notice: notice.is_some(),
    }
}

/// The most roles above the bot looked into.
const ABOVE_MAX: usize = 10;

/// The roles above the bot that a person holds (the first page of each role's members;
/// a role the host would not list counts as held).
fn held_above(ctx: &Context, standing: &Standing) -> Vec<Role> {
    let members = ctx.community().members();
    standing
        .above_me()
        .into_iter()
        .take(ABOVE_MAX)
        .filter(|r| {
            members
                .with_role(&r.role_id)
                .take(100)
                .any(|m| m.map_or(true, |m| !m.is_bot()))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "BOTMEMBER";

    fn deny(target: OverrideTarget, bits: Permissions) -> PermissionOverride {
        PermissionOverride {
            target,
            allow: 0,
            deny: bits.bits(),
        }
    }

    fn allow(target: OverrideTarget, bits: Permissions) -> PermissionOverride {
        PermissionOverride {
            target,
            allow: bits.bits(),
            deny: 0,
        }
    }

    fn everyone() -> OverrideTarget {
        OverrideTarget::Role(EVERYONE_ROLE_ID.into())
    }

    #[test]
    fn overrides_are_layered_as_the_host_does() {
        let base = BOT_ALLOW;
        let mine = vec!["BOTROLE".to_owned()];
        // Nothing in the way.
        assert!(trace(base, &[], ME, &mine, BOT_ALLOW).is_empty());
        // @everyone denies Move Members: missing, and why.
        let o = [deny(everyone(), Permissions::MOVE_MEMBERS)];
        assert_eq!(
            trace(base, &o, ME, &mine, BOT_ALLOW),
            [(Permissions::MOVE_MEMBERS, Why::Override(Target::Everyone))]
        );
        // A role of the bot's allows it back: held.
        let o = [
            deny(everyone(), Permissions::MOVE_MEMBERS),
            allow(
                OverrideTarget::Role("BOTROLE".into()),
                Permissions::MOVE_MEMBERS,
            ),
        ];
        assert!(trace(base, &o, ME, &mine, BOT_ALLOW).is_empty());
        // Another role's override is not the bot's.
        let o = [deny(
            OverrideTarget::Role("MOD".into()),
            Permissions::CONNECT,
        )];
        assert!(trace(base, &o, ME, &mine, BOT_ALLOW).is_empty());
        // Connect denied: Move Members goes with it.
        let o = [deny(everyone(), Permissions::CONNECT)];
        assert_eq!(
            trace(base, &o, ME, &mine, BOT_ALLOW),
            [
                (Permissions::CONNECT, Why::Override(Target::Everyone)),
                (Permissions::MOVE_MEMBERS, Why::NeedsConnect)
            ]
        );
        // A member override for the bot beats its roles' allow.
        let o = [
            allow(
                OverrideTarget::Role("BOTROLE".into()),
                Permissions::MANAGE_ROLES,
            ),
            deny(OverrideTarget::Member(ME.into()), Permissions::MANAGE_ROLES),
        ];
        assert_eq!(
            trace(base, &o, ME, &mine, BOT_ALLOW),
            [(Permissions::MANAGE_ROLES, Why::Override(Target::Me))]
        );
        // What no role grants, and nothing allows.
        let base = BOT_ALLOW.difference(Permissions::MOVE_MEMBERS);
        assert_eq!(
            trace(base, &[], ME, &mine, BOT_ALLOW),
            [(Permissions::MOVE_MEMBERS, Why::Roles)]
        );
        // Without View Channel, nothing else in the channel.
        let o = [deny(everyone(), Permissions::VIEW_CHANNEL)];
        let t = trace(BOT_ALLOW, &o, ME, &mine, BOT_ALLOW);
        assert_eq!(
            t[0],
            (Permissions::VIEW_CHANNEL, Why::Override(Target::Everyone))
        );
        assert_eq!(t[1].1, Why::NeedsView);
        // An administrator holds everything.
        assert!(trace(Permissions::ADMINISTRATOR, &o, ME, &mine, BOT_ALLOW).is_empty());
    }
}
