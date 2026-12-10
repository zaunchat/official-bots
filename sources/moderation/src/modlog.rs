//! The mod log: a channel the owner picks, where the bot posts an entry (an embed) for each of
//! its actions and for what happens around them. Each entry is a title, a color and a few
//! "**Name:** value" lines.

//!
//! The colors are the SDK's (`text::color`): red for bans, orange for timeouts and kicks,
//! yellow for warnings, green for what is lifted, violet for purges, gray for deletions and
//! the log's first entry. Edits and cleared warnings keep the bot's own blue.

use zaun_bot::messages;
use zaun_bot::prelude::*;
use zaun_bot::text::{key_values, truncate};
use zaun_bot::time::now_ms;

use crate::Moderation;

pub use zaun_bot::text::color::{GRAY, GREEN, ORANGE, RED, VIOLET, YELLOW};
/// Edits, and warnings cleared.
pub const BLUE: u32 = 0x0019_71c2;

/// A mod-log entry.
pub fn entry(title: &str, color: u32, lines: &[(&str, String)]) -> EmbedBuilder {
    let lines: Vec<(&str, &str)> = lines.iter().map(|(k, v)| (*k, v.as_str())).collect();
    EmbedBuilder::new()
        .title(title)
        .color(color)
        .description(key_values(&lines))
        .timestamp(now_ms())
}

/// The reason line of an entry.
pub fn reason_line(reason: Option<&str>) -> String {
    reason.map_or("*(none given)*".to_owned(), |r| truncate(r, 1000))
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
