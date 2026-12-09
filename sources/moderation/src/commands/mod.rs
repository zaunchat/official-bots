//! The slash commands. Each file holds one command: its definition (`definition`) and what it
//! does (`run`). To add a command, add a file and list it in `all` and `run` below.
//!
//! The permission each command asks for (`default_member_permissions`) decides who is offered
//! it at first; the owner can change that.

mod ban;
mod clearwarns;
mod kick;
mod mod_settings;
mod purge;
mod timeout;
mod unban;
mod untimeout;
mod warn;
mod warnings;

use zaun_bot::prelude::*;
use zaun_bot::types::OptionKind;

use crate::{Moderation, settings};

/// `KICK_MEMBERS`.
const KICK_MEMBERS: u64 = 1 << 7;
/// `BAN_MEMBERS`.
const BAN_MEMBERS: u64 = 1 << 8;
/// `TIMEOUT_MEMBERS`: also who may warn.
const TIMEOUT_MEMBERS: u64 = 1 << 9;
/// `MANAGE_MESSAGES`.
const MANAGE_MESSAGES: u64 = 1 << 18;
/// `default_member_permissions(0)`: the owner only.
const OWNER_ONLY: u64 = 0;

/// Every command the bot offers; the host shows them in the command picker.
pub fn all() -> Vec<ApplicationCommand> {
    vec![
        warn::definition(),
        warnings::definition(),
        clearwarns::definition(),
        timeout::definition(),
        untimeout::definition(),
        kick::definition(),
        ban::definition(),
        unban::definition(),
        purge::definition(),
        mod_settings::definition(),
    ]
}

/// Runs the command a member used.
pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandData) {
    match command.name.as_str() {
        warn::NAME => warn::run(bot, ctx, command),
        warnings::NAME => warnings::run(ctx, command),
        clearwarns::NAME => clearwarns::run(bot, ctx, command),
        timeout::NAME => timeout::run(bot, ctx, command),
        untimeout::NAME => untimeout::run(bot, ctx, command),
        kick::NAME => kick::run(bot, ctx, command),
        ban::NAME => ban::run(bot, ctx, command),
        unban::NAME => unban::run(bot, ctx, command),
        purge::NAME => purge::run(bot, ctx, command),
        mod_settings::NAME => mod_settings::run(bot, ctx, command),
        _ => {}
    }
}

/// The suggestions for the option a member is typing in.
pub fn autocomplete(command: &CommandData) -> Vec<Choice> {
    match command.name.as_str() {
        unban::NAME => unban::autocomplete(command),
        _ => Vec::new(),
    }
}

/// The required `member` option of the commands that act on a member.
fn member_option(what: &str) -> CommandOptionBuilder {
    CommandOptionBuilder::new(OptionKind::User, "member", what).required()
}

/// The `reason` option, up to the host's 512 characters.
fn reason_option(what: &str) -> CommandOptionBuilder {
    CommandOptionBuilder::string("reason", what).length(1, 512)
}

/// The reason the moderator gave, trimmed (none when empty). When it can't be used, the
/// moderator is told why and the outer `Option` is none.
fn reason(ctx: &Context, command: &CommandData) -> Option<Option<String>> {
    match settings::check_reason(command.str("reason")) {
        Ok(r) => Some(r),
        Err(why) => {
            let _ = ctx.reply_ephemeral(format!("I can't use that reason: {why}."));
            None
        }
    }
}
