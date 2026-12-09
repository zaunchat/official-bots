//! A message in the counting channel: play it as a number.
//!
//! - the right number counts (🎉 on every multiple of 1000);
//! - a copy of the number just counted, within two seconds, is deleted and forgiven;
//! - a wrong number is deleted, the streak starts again from 1, and a notice says why;
//! - anything that isn't a number is deleted.

use zaun_bot::prelude::*;

use super::remove;
use crate::game::{Outcome, parse_number};
use crate::{Counting, text};

/// The reaction on every multiple of 1000.
const MILESTONE_EMOJI: &str = "🎉";

pub fn handle(bot: &mut Counting, ctx: &EventContext, message: &Message) {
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
    if is_bot(bot, &message.author_id) {
        return;
    }
    let number = parse_number(&message.content);
    let outcome = bot.game.play(
        &message.author_id,
        &message.message_id,
        number,
        message.created_at,
    );
    match outcome {
        Outcome::NotANumber | Outcome::Late => remove(message),
        Outcome::Counted { milestone, .. } => {
            bot.save();
            if milestone && let Err(e) = message.react(MILESTONE_EMOJI) {
                log_info!("no milestone reaction: {}", e.code);
            }
        }
        Outcome::Broken { at, expected, said } => {
            bot.save();
            remove(message);
            let notice = text::broken(&message.author_id, at, expected, said);
            if let Err(e) = bot.notices.post(&message.channel_id, notice) {
                log_info!("no streak notice: {}", e.code);
            }
        }
    }
}

/// Whether `member_id` is a bot (looked up once; unknown means a person). Bots never count.
fn is_bot(bot: &mut Counting, member_id: &str) -> bool {
    if let Some(&known) = bot.bots.get(member_id) {
        return known;
    }
    let is_bot = zaun_bot::community::get_member(member_id).is_ok_and(|m| m.is_bot());
    if bot.bots.len() > 10_000 {
        bot.bots.clear();
    }
    bot.bots.insert(member_id.to_owned(), is_bot);
    is_bot
}
