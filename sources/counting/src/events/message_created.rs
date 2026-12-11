//! A message in the counting channel: play it as a number.
//!
//! - the right number counts (🎉 on every multiple of 1000);
//! - a copy of the number just counted, within two seconds, is deleted and forgiven;
//! - a wrong number is deleted and a short notice says what comes next; the count goes on;
//! - anything that isn't a number is deleted.

use zaun_bot::prelude::*;
use zaun_bot::time::now_ms;

use super::remove;
use crate::game::{Outcome, parse_number};
use crate::{Counting, text};

/// The reaction on every multiple of 1000.
const MILESTONE_EMOJI: &str = "🎉";

pub fn handle(bot: &mut Counting, ctx: &Context, message: &Message) {
    if bot.game.channel.as_deref() != Some(&message.channel_id)
        || ctx.is_me(&message.author_id)
        || message.interaction.is_some()
    {
        return;
    }
    // Without `message_content` every message reads empty, so empty text is judged only when
    // the message carries files (a picture alone is not a number). A sticker alone carries
    // neither and stays.
    if message.content.trim().is_empty() && message.attachments.is_empty() {
        return;
    }
    if is_bot(bot, ctx, &message.author_id) {
        return;
    }
    // Only a message newer than every one judged, and fresh: one the host hands over again
    // (zaun-host 0.9.0 replayed whole channels on restart) or late is left as it is.
    let fresh = bot.game.check(
        &message.message_id,
        message.sequence,
        message.created_at,
        now_ms(),
    );
    if let Err(why) = fresh {
        log_info!("left alone ({why:?}): a message that is not new");
        return;
    }
    bot.game.judged(message.sequence);
    let number = parse_number(&message.content);
    let outcome = bot.game.play(
        &message.author_id,
        &message.message_id,
        number,
        message.created_at,
    );
    match outcome {
        Outcome::NotANumber | Outcome::Late => {
            let _ = bot.save();
            remove(bot, message);
        }
        Outcome::Counted { milestone, .. } => {
            let _ = bot.save();
            if milestone && let Err(e) = message.react(MILESTONE_EMOJI) {
                log_info!("no milestone reaction: {}", e.code);
            }
        }
        Outcome::Wrong { expected, .. } => {
            let _ = bot.save();
            remove(bot, message);
            let notice = text::wrong(&message.author_id, expected);
            if let Err(e) = bot.notices.post(&message.channel_id, notice) {
                log_info!("no notice for a wrong number: {}", e.code);
            }
        }
    }
}

/// Whether `member_id` is a bot (looked up once; unknown means a person). Bots never count.
pub fn is_bot(bot: &mut Counting, ctx: &Context, member_id: &str) -> bool {
    if let Some(&known) = bot.bots.get(member_id) {
        return known;
    }
    let is_bot = ctx
        .community()
        .members()
        .fetch(member_id)
        .is_ok_and(|m| m.is_bot());
    if bot.bots.len() > 10_000 {
        bot.bots.clear();
    }
    bot.bots.insert(member_id.to_owned(), is_bot);
    is_bot
}
