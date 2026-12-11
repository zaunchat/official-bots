//! The bot's words, apart from the logic.

use zaun_bot::mention;

use crate::model::{Room, Settings};
use crate::setup::{Place, Report, Target, Why};
use crate::standing::Reach;

/// A wait in milliseconds, in words ("45 seconds", "2 minutes").
fn wait(ms: u64) -> String {
    zaun_bot::duration::describe(std::time::Duration::from_millis(ms.max(1_000)), 1)
}

pub fn go_back(member: &str, room: &str) -> String {
    format!(
        "{}, you already have a room: {}. Join it from there.",
        mention::member(member),
        mention::channel(room)
    )
}

pub fn too_many_rooms(member: &str) -> String {
    format!(
        "{}, there are as many voice rooms as I can keep right now. Try again when one empties.",
        mention::member(member)
    )
}

pub fn cooldown(member: &str, wait_ms: u64) -> String {
    format!(
        "{}, you can have a new room made in {}.",
        mention::member(member),
        wait(wait_ms)
    )
}

pub fn not_made(member: &str, code: &str) -> String {
    format!(
        "{}, I couldn't make your room: {}",
        mention::member(member),
        refused(code)
    )
}

pub fn join_yourself(member: &str, room: &str, reserve_s: u32) -> String {
    format!(
        "{}, your room {} is ready, but I can't move you into it. Join it within {} seconds, \
         or it is deleted.",
        mention::member(member),
        mention::channel(room),
        reserve_s
    )
}

/// A host refusal, in plain words.
pub fn refused(code: &str) -> String {
    match code {
        "FORBIDDEN" => "I'm missing a permission there (Manage Channels, Manage Roles, \
                        Connect or Move Members), or the member's role is above mine."
            .to_owned(),
        "NOT_FOUND" => "that channel or member is gone.".to_owned(),
        "RATE_LIMITED" => "too many changes at once. Try again in a moment.".to_owned(),
        "CONFLICT" => "the community is at its limit of channels.".to_owned(),
        "QUOTA_EXCEEDED" => "my storage is full. Ask the community owner.".to_owned(),
        other => format!("the host said {other}."),
    }
}

pub fn no_room(hubs: &[String]) -> String {
    if hubs.is_empty() {
        "You have no voice room, and no channel makes one yet. The staff set it up with \
         `/voicerooms hub-add`."
            .to_owned()
    } else {
        format!(
            "You have no voice room. Join {} to get one.",
            hubs.join(" or ")
        )
    }
}

pub fn not_owner(owner: &str) -> String {
    format!(
        "This room is {}'s: only they can change it.",
        mention::member(owner)
    )
}

pub const fn empty_name() -> &'static str {
    "Give the room a name of 1 to 100 characters."
}

pub fn renamed(name: &str) -> String {
    format!("Your room is now called **{name}**.")
}

pub fn limit_set(limit: Option<u32>) -> String {
    match limit {
        Some(n) => format!(
            "Your room takes at most {n} {}. When it is full, only you and those you invited \
             can join.",
            if n == 1 { "member" } else { "members" }
        ),
        None => "Your room has no limit now.".to_owned(),
    }
}

pub fn locked(on: bool) -> String {
    if on {
        "🔒 Locked: only you, the members you invited and the staff can join.".to_owned()
    } else {
        "🔓 Unlocked: anyone who can see the room can join.".to_owned()
    }
}

pub fn hidden(on: bool) -> String {
    if on {
        "🙈 Hidden: only you, the members you invited and the staff see it.".to_owned()
    } else {
        "👀 Shown: everyone who can see voice channels here sees it.".to_owned()
    }
}

pub fn invited(member: &str) -> String {
    format!(
        "{} may see and join your room, even locked or hidden.",
        mention::member(member)
    )
}

pub fn invited_above(member: &str) -> String {
    format!(
        "{} is noted as invited. Their role is above mine, so their own permissions decide \
         whether they can join.",
        mention::member(member)
    )
}

pub fn kicked(member: &str) -> String {
    format!(
        "{} is out of your room and can't join it again.",
        mention::member(member)
    )
}

pub fn kick_above(member: &str) -> String {
    format!(
        "I can't keep {} out: their role is above mine.",
        mention::member(member)
    )
}

pub const fn kick_owner() -> &'static str {
    "I can't keep the community owner out: nobody acts on the owner."
}

pub const fn not_yourself() -> &'static str {
    "You can't kick yourself out of your own room."
}

pub const fn not_me() -> &'static str {
    "I keep my place in every room I made, so I can look after it."
}

pub fn list_full() -> String {
    format!(
        "Your room already lists {} members; remove one first.",
        crate::model::MAX_LISTED
    )
}

pub const fn already_yours() -> &'static str {
    "That's already your room."
}

pub fn transfer_not_here(member: &str) -> String {
    format!(
        "{} isn't in your room: you can hand it only to someone in it.",
        mention::member(member)
    )
}

pub fn transferred(member: &str) -> String {
    format!("The room is {}'s now.", mention::member(member))
}

pub const fn claim_not_in_room() -> &'static str {
    "Join the room you want to claim first."
}

pub fn owner_still_here(owner: &str) -> String {
    format!(
        "{} is still in the room: ask them to hand it over.",
        mention::member(owner)
    )
}

pub const fn one_room_each() -> &'static str {
    "You already have a room of your own."
}

pub const fn claimed() -> &'static str {
    "The room is yours now: `/room` or `/room panel` to change it."
}

/// `/voicerooms hub-add`'s answer: the hub, then the setup check's findings.
pub fn hub_added(channel: &str, category: Option<&str>, report: &Report, s: &Settings) -> String {
    let rooms_in = category.map_or_else(String::new, |c| format!(" in {}", mention::channel(c)));
    let mut out = if report.problems.is_empty() {
        format!(
            "{} is a hub now: joining it makes a member their own room{rooms_in}.",
            mention::channel(channel)
        )
    } else {
        format!(
            "{} is a hub now, but I'm missing what it needs:",
            mention::channel(channel)
        )
    };
    let more = setup(report, s);
    if !more.is_empty() {
        out.push('\n');
        out.push_str(&more);
    }
    out
}

/// Where a permission is missing.
fn place(p: &Place) -> String {
    match p {
        Place::Community => "community-wide".to_owned(),
        Place::Channel(c) => format!("in {}", mention::channel(c)),
    }
}

/// Why it is missing, and what to change.
fn why(w: &Why, report: &Report) -> String {
    match w {
        Why::Roles => match report.standing.my_role() {
            Some(r) => format!(
                "none of my roles grant it: give it to my role **{}** in Roles",
                r.name
            ),
            None => "none of my roles grant it".to_owned(),
        },
        Why::Override(Target::Everyone) => "denied by an override for @everyone".to_owned(),
        Why::Override(Target::Role(r)) => {
            format!("denied by an override for {}", mention::role(r))
        }
        Why::Override(Target::Me) => "denied by an override for me".to_owned(),
        Why::NeedsView => "I don't have View Channel there".to_owned(),
        Why::NeedsConnect => "I don't have Connect there".to_owned(),
        Why::CantSee => "I can't see it: allow me View Channel there".to_owned(),
        Why::Unread(code) => format!("I couldn't check: the host said {code}"),
        Why::Other => "the host says I don't have it there".to_owned(),
    }
}

/// The setup check in words: what is missing and where, who is out of my reach, and what
/// happens to the owner. Empty when there is nothing to say.
pub fn setup(report: &Report, s: &Settings) -> String {
    let mut lines: Vec<String> = report
        .problems
        .iter()
        .map(|p| {
            format!(
                "- **{}** {} ({}).",
                p.bits.describe(),
                place(&p.place),
                why(&p.why, report)
            )
        })
        .collect();
    let above = &report.above;
    if !above.is_empty() {
        let names: Vec<String> = above
            .iter()
            .take(5)
            .map(|r| format!("**{}**", r.name))
            .collect();
        let more = if above.len() > 5 { ", …" } else { "" };
        let mine = report
            .standing
            .my_role()
            .map_or_else(String::new, |r| format!(" (**{}**)", r.name));
        lines.push(format!(
            "I can't move or set overrides for members whose top role is at or above \
             mine{mine}: members with {}{more}. Their rooms are still made, and I tell them \
             where to go; move my role above theirs in Roles if you want me to move them in.",
            names.join(", "),
        ));
    }
    if !s.hubs.is_empty() || !report.problems.is_empty() {
        let tell = s.notice.as_deref().map_or_else(
            || {
                ". Set a notice channel (`/voicerooms settings notice-channel`) and I'll tell \
                 them where it is."
                    .to_owned()
            },
            |n| format!(", and I tell them where it is in {}.", mention::channel(n)),
        );
        lines.push(format!(
            "Nobody moves the community owner, me included: their room is made and waits {} \
             seconds for them to join it{tell}",
            s.reserve_s
        ));
    }
    lines.join("\n")
}

/// A member the bot can't move (the owner, or a role at or above its own): their room is
/// ready, and waits for them.
pub fn walk_over(member: &str, room: &str, reserve_s: u32, reach: Reach, can_join: bool) -> String {
    let who = mention::member(member);
    let room = mention::channel(room);
    match (reach, can_join) {
        (Reach::Owner, _) => format!(
            "{who}, your room {room} is ready. I can't move the community owner, so join it \
             yourself within {reserve_s} seconds, or it is deleted."
        ),
        (_, true) => format!(
            "{who}, your room {room} is ready. Your role is above mine, so I can't move you: \
             join it yourself within {reserve_s} seconds, or it is deleted."
        ),
        (_, false) => format!(
            "{who}, your room {room} is ready, but your role is above mine, so I can't move \
             you or let you in, and your roles don't let you connect to it. Ask the staff to \
             move my role above yours. It waits {reserve_s} seconds."
        ),
    }
}

/// Said with a lock or hide when the owner's role is above the bot's and their roles alone
/// don't let them in.
pub const fn shut_out_warning() -> &'static str {
    " Your role is above mine, so I can't keep a way in for you: once you leave, you may not \
     get back in. Unlock or show it again, or ask the staff to move my role above yours."
}

pub fn settings(s: &Settings) -> String {
    let notice = s
        .notice
        .as_deref()
        .map_or_else(|| "none".to_owned(), mention::channel);
    format!(
        "**Names:** `{}`\n**An empty room goes after:** {} seconds\n**A room waits for a member \
         I couldn't move for:** {} seconds\n**Between two new rooms, a member waits:** {} \
         seconds\n**Notices:** {}",
        s.template, s.grace_s, s.reserve_s, s.cooldown_s, notice
    )
}

pub fn status(s: &Settings, rooms: &[Room], report: &Report) -> String {
    let mut out = String::from("**Hubs**\n");
    if s.hubs.is_empty() {
        out.push_str("None yet: `/voicerooms hub-add`.\n");
    }
    for h in &s.hubs {
        let category = h
            .category
            .as_deref()
            .map_or_else(|| "its own category".to_owned(), mention::channel);
        let limit = h.limit.map_or_else(String::new, |n| format!(", limit {n}"));
        out.push_str(&format!(
            "- {} → rooms in {category}{limit}\n",
            mention::channel(&h.channel)
        ));
    }
    out.push_str("\n**Setup check**\n");
    if report.problems.is_empty() {
        out.push_str("I have every permission the hubs need.\n");
    }
    let more = setup(report, s);
    if !more.is_empty() {
        out.push_str(&more);
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&settings(s));
    out.push_str(&format!("\n\n**Rooms open:** {}\n", rooms.len()));
    for r in rooms.iter().take(20) {
        out.push_str(&format!(
            "- {} of {}: {} in it{}{}\n",
            mention::channel(&r.channel),
            mention::member(&r.owner),
            r.occupants.len(),
            if r.locked { ", locked" } else { "" },
            if r.hidden { ", hidden" } else { "" },
        ));
    }
    if rooms.len() > 20 {
        out.push_str(&format!("…and {} more.\n", rooms.len() - 20));
    }
    out
}

/// The panel's description of `room`.
pub fn panel(room: &Room) -> String {
    let limit = room
        .limit
        .map_or_else(|| "no limit".to_owned(), |n| format!("at most {n}"));
    let names = |ids: &[String]| {
        if ids.is_empty() {
            "nobody".to_owned()
        } else {
            ids.iter()
                .map(|m| mention::member(m))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    format!(
        "{}\n**Owner:** {}\n**In it:** {} ({limit})\n**Joining:** {}\n**Seen by:** {}\n\
         **Invited:** {}\n**Kept out:** {}",
        mention::channel(&room.channel),
        mention::member(&room.owner),
        room.occupants.len(),
        if room.locked || room.is_full() {
            "you, those you invited and the staff"
        } else {
            "anyone who sees it"
        },
        if room.hidden {
            "you, those you invited and the staff"
        } else {
            "everyone"
        },
        names(&room.invited),
        names(&room.kicked),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_read_well() {
        assert_eq!(wait(45_000), "45 seconds");
        assert_eq!(wait(60_000), "1 minute");
        assert_eq!(wait(10), "1 second");
    }
}
