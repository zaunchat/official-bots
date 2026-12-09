//! Someone joined the community: welcome them in the welcome channel, and send them the
//! direct message when the owner wrote one. Bots are never welcomed.

use zaun_bot::prelude::*;

use crate::{Welcome, settings};

pub fn handle(bot: &Welcome, ctx: &EventContext, member: &Member) {
    if member.is_bot() || !bot.settings.active() {
        return;
    }
    if let Some(channel) = bot.settings.channel.as_deref()
        && let Err(e) = ctx.send(
            channel,
            bot.channel_welcome(&member.member_id, &member.display_name),
        )
    {
        log_info!("no channel welcome for {}: {}", member.member_id, e.code);
    }
    if let Some(dm) = bot.settings.dm.as_deref() {
        let (text, _) = settings::fill(dm, &member.display_name, &member.display_name);
        // A member who turned off messages from bots is left alone.
        if let Err(e) = member.send(text) {
            log_info!("no welcome DM for {}: {}", member.member_id, e.code);
        }
    }
}
