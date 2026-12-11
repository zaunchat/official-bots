//! A timer fired. `empty:<channel>`: an empty room's grace ended, so it is deleted if it is
//! still empty (the SDK's scheduler re-arms these after a restart).

use zaun_bot::prelude::*;

use crate::{VoiceRooms, rooms};

pub fn handle(bot: &mut VoiceRooms, ctx: &Context, id: u64, tag: &str) {
    let Some(fired) = bot.timers.fired(id, tag) else {
        return;
    };
    if let Some(channel) = fired.name.strip_prefix("empty:") {
        rooms::delete_if_empty(bot, ctx, channel);
    }
}
