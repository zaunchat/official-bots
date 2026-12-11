//! A ban was lifted: the bot forgets it, and the mod log records it unless the bot lifted it
//! itself (`/unban` logged it already).

use zaun_bot::prelude::*;
use zaun_bot::types::MemberUnban;

use super::by_line;
use crate::Moderation;
use crate::bans;
use crate::modlog::{self, GREEN, entry, reason_line};

pub fn handle(bot: &Moderation, ctx: &Context, unban: &MemberUnban) {
    bans::forget(&unban.member_id);
    if unban.by.as_deref().is_some_and(|by| ctx.is_me(by)) {
        return;
    }
    modlog::post(
        bot,
        entry(
            "Unbanned",
            GREEN,
            &[
                ("Member", mention::member(&unban.member_id)),
                ("By", by_line(unban.by.as_deref())),
                ("Reason", reason_line(unban.reason.as_deref())),
            ],
        ),
    );
}
