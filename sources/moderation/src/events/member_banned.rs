//! Someone else banned a member (in the app, or another bot): the bot remembers the ban for
//! `/unban`'s suggestions, and the mod log records it. Bans made through the bot were logged
//! by `/ban` already.

use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;
use zaun_bot::types::MemberBan;

use super::by_line;
use crate::Moderation;
use crate::bans::{self, BanRecord};
use crate::modlog::{self, RED, entry, reason_line};

pub fn handle(bot: &Moderation, ctx: &Context, ban: &MemberBan) {
    if ban.by.as_deref().is_some_and(|by| ctx.is_me(by)) {
        return; // logged when the bot did it
    }
    bans::remember(BanRecord {
        member: ban.member_id.clone(),
        name: None,
        reason: ban.reason.clone(),
        at: now_ms(),
        by_me: false,
    });
    modlog::post(
        bot,
        entry(
            "Banned",
            RED,
            &[
                ("Member", mention::member(&ban.member_id)),
                ("By", by_line(ban.by.as_deref())),
                ("Reason", reason_line(ban.reason.as_deref())),
            ],
        ),
    );
}
