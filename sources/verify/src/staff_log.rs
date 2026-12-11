//! The staff log: a short embed in the log channel the staff picked, for each member verified,
//! out of tries or kicked, and when raid mode starts or ends. Nothing is logged without a log
//! channel; a log the bot can't post to is skipped.

use zaun_bot::prelude::*;

use crate::store::Db;

/// Green, amber and red.
pub const GOOD: u32 = 0x2e_a0_43;
pub const WARN: u32 = 0xd2_99_22;
pub const BAD: u32 = 0xcf_22_2e;

/// Posts `title` and `text` to the log channel, if there is one.
pub fn note(db: &Db, ctx: &Context, color: u32, title: &str, text: &str) {
    let Some(channel) = db.settings().log else {
        return;
    };
    let embed = CreateEmbed::new()
        .title(title)
        .description(text)
        .color(color)
        .timestamp(crate::clock::now_ms());
    if let Err(e) = ctx
        .channel(channel)
        .send(CreateMessage::new().embed(embed).silent())
    {
        ctx.log().info(format!("staff log not posted: {}", e.code));
    }
}
