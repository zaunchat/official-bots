//! The member a moderation command acts on: who the moderator picked, whether the moderator
//! may act on them (checked the way the host would, see `rank.rs`), and telling them by direct
//! message what was done.

use std::collections::HashMap;

use zaun_bot::prelude::*;
use zaun_bot::types::OptionValue;
use zaun_bot::{community, messages};

use crate::{Moderation, rank};

/// The member named by option `name`: the command's resolved copy, or the host's.
pub fn picked(command: &CommandData, name: &str) -> Option<Member> {
    let Some(OptionValue::Id(id)) = command.value(name) else {
        return None;
    };
    command
        .resolved
        .members
        .iter()
        .find(|m| &m.member_id == id)
        .cloned()
        .or_else(|| community::get_member(id).ok())
}

/// The member named by the `member` option, once the moderator may act on them. Otherwise the
/// moderator is told why not, and there is none.
pub fn target(bot: &Moderation, ctx: &Context, command: &CommandData) -> Option<Member> {
    let Some(target) = picked(command, "member") else {
        let _ = ctx.reply_ephemeral("Pick a member.");
        return None;
    };
    may_act(bot, ctx, &target).then_some(target)
}

/// The role positions of the community, by role id.
fn positions() -> HashMap<String, u32> {
    community::list_roles()
        .map(|roles| roles.into_iter().map(|r| (r.role_id, r.position)).collect())
        .unwrap_or_default()
}

/// Whether the invoker may act on `target`; tells them why not.
fn may_act(bot: &Moderation, ctx: &Context, target: &Member) -> bool {
    let check = rank::check(
        (&ctx.member.member_id, &ctx.member.role_ids),
        (&target.member_id, &target.role_ids),
        bot.settings.owner.as_deref(),
        bot.me.as_deref(),
        &positions(),
    );
    match check {
        Ok(()) => true,
        Err(why) => {
            let _ = ctx.reply_ephemeral(why.say(bot.settings.owner.is_some()));
            false
        }
    }
}

/// Tells a member by direct message, when the owner turned that on. Whether it arrived.
pub fn notify(bot: &Moderation, member: &str, text: String) -> bool {
    if !bot.settings.notify {
        return false;
    }
    match messages::dm(member, &Reply::new().content(text).build()) {
        Ok(_) => true,
        Err(e) => {
            log_info!("no direct message to {member}: {}", e.code);
            false
        }
    }
}
