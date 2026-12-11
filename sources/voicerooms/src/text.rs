//! The bot's words, apart from the logic.

use zaun_bot::mention;

use crate::model::{Room, Settings};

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

pub fn hub_added(channel: &str) -> String {
    format!(
        "{} is a hub now: joining it makes a member their own room. I need **Manage \
         Channels**, **Manage Roles**, **Connect** and **Move Members** in it and in the \
         category the rooms go in (and **Send Messages** in the notice channel, if you set one).",
        mention::channel(channel)
    )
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

pub fn status(s: &Settings, rooms: &[Room]) -> String {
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
