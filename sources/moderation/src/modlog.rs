//! The mod log: a channel the owner picks, where the bot posts an entry (an embed) for each of
//! its actions and for what happens around them. Each entry is a title, a color and a few
//! "**Name:** value" lines.

use zaun_bot::messages;
use zaun_bot::prelude::*;

use crate::text::cut;
use crate::{Moderation, now};

/// Bans.
pub const RED: u32 = 0x00e0_3131;
/// Timeouts and kicks.
pub const ORANGE: u32 = 0x00f0_8c00;
/// Warnings.
pub const YELLOW: u32 = 0x00f5_9f00;
/// Lifted bans and timeouts.
pub const GREEN: u32 = 0x002f_9e44;
/// Edits, and warnings cleared.
pub const BLUE: u32 = 0x0019_71c2;
/// Purges.
pub const VIOLET: u32 = 0x0070_48e8;
/// Deletions, and the log's first entry.
pub const GRAY: u32 = 0x0086_8e96;

/// A mod-log entry.
pub fn entry(title: &str, color: u32, lines: &[(&str, String)]) -> EmbedBuilder {
    let text = lines
        .iter()
        .map(|(k, v)| format!("**{k}:** {v}"))
        .collect::<Vec<_>>()
        .join("\n");
    EmbedBuilder::new()
        .title(title)
        .color(color)
        .description(text)
        .timestamp(now())
}

/// The reason line of an entry.
pub fn reason_line(reason: Option<&str>) -> String {
    reason.map_or("*(none given)*".to_owned(), |r| cut(r, 1000))
}

/// Posts an entry in the mod log, if there is one. Returns where it went (channel, message).
pub fn post(bot: &Moderation, embed: EmbedBuilder) -> Option<(String, String)> {
    let channel = bot.settings.log_channel.clone()?;
    match messages::send(&channel, &Reply::new().embed(embed).silent().build(), None) {
        Ok(id) => Some((channel, id)),
        Err(e) => {
            log_info!("mod log not written: {}", e.code);
            None
        }
    }
}
