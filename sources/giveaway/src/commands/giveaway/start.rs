//! `/giveaway start prize duration winners [channel] [role] [host-can-win]`: posts the card
//! with the **Enter** button, here (as the answer) or in the channel picked, and arms its end.

use zaun_bot::prelude::*;
use zaun_bot::types::OptionValue;
use zaun_bot::{community, messages};

use crate::model::{self, Giveaway, MAX_RUNNING, Status};
use crate::{Giveaways, duration, lifecycle, now, render, store};

/// Channel kinds a card can be posted in.
const POSTABLE: [&str; 2] = ["text", "announcement"];

pub fn run(bot: &mut Giveaways, ctx: &Context, command: &CommandData) {
    let prize = match model::prize(command.str("prize").unwrap_or_default()) {
        Ok(p) => p,
        Err(why) => {
            let _ = ctx.reply_ephemeral(format!("I can't start that giveaway: {why}."));
            return;
        }
    };
    let secs = match duration::parse(command.str("duration").unwrap_or_default()) {
        Ok(s) => s,
        Err(why) => {
            let _ = ctx.reply_ephemeral(format!("I can't start that giveaway: {why}."));
            return;
        }
    };
    let winners = command
        .int("winners")
        .and_then(|n| u8::try_from(n).ok())
        .unwrap_or(1)
        .clamp(1, model::MAX_WINNERS);

    // Where: the channel picked, or this one.
    let (channel, channel_name) = match command.value("channel") {
        Some(OptionValue::Id(id)) => {
            let resolved = command
                .resolved
                .channels
                .iter()
                .find(|c| &c.channel_id == id);
            if let Some(c) = resolved
                && !POSTABLE.contains(&c.kind.as_str())
            {
                let _ = ctx.reply_ephemeral(format!(
                    "I can't post a giveaway in #{}: pick a text channel.",
                    c.name
                ));
                return;
            }
            (id.clone(), resolved.map(|c| c.name.clone()))
        }
        _ => (
            ctx.channel_id.clone(),
            community::get_channel(&ctx.channel_id).ok().map(|c| c.name),
        ),
    };
    let here = channel == ctx.channel_id;
    // A role to enter, unless it is @everyone (which everyone has anyway).
    let (role, role_name) = match command.value("role") {
        Some(OptionValue::Id(id)) => {
            let name = command
                .resolved
                .roles
                .iter()
                .find(|r| &r.role_id == id)
                .map(|r| r.name.clone());
            if name.as_deref() == Some("@everyone") {
                (None, None)
            } else {
                (Some(id.clone()), name)
            }
        }
        _ => (None, None),
    };

    let running = store::all().iter().filter(|g| g.is_running()).count();
    if running >= MAX_RUNNING {
        let _ = ctx.reply_ephemeral(format!(
            "{MAX_RUNNING} giveaways are running already, the most at once. End or cancel one \
             first (`/giveaway list`)."
        ));
        return;
    }
    let number = match store::next_number() {
        Ok(n) => n,
        Err(code) => {
            log_info!("giveaway number not saved: {code}");
            let _ = ctx.reply_ephemeral(
                "I can't save a new giveaway right now (my storage is full or not granted). \
                 Ask the community owner.",
            );
            return;
        }
    };
    let t = now();
    let mut g = Giveaway {
        number,
        prize,
        winners,
        channel: channel.clone(),
        channel_name,
        message: None,
        host: ctx.member.member_id.clone(),
        host_name: ctx.member.display_name.clone(),
        host_can_win: command.bool("host-can-win").unwrap_or(true),
        role,
        role_name,
        started_at: t,
        ends_at: t + secs,
        status: Status::Running,
        ended_at: None,
        entries: 0,
        drawn: Vec::new(),
        rerolled: Vec::new(),
    };
    if let Err(code) = store::save(&g) {
        log_info!("giveaway #{number} not saved: {code}");
        let _ = ctx.reply_ephemeral(
            "I can't save a new giveaway right now (my storage is full or not granted). Ask the \
             community owner.",
        );
        return;
    }

    // Here, the card is the answer; elsewhere, it is posted there and the answer says so.
    let card = render::card(&g, t);
    let posted = if here {
        ctx.reply(card).map_err(|e| e.code)
    } else {
        messages::send(&channel, &card.build(), None)
            .map(Some)
            .map_err(|e| e.code)
    };
    let message = match posted {
        Ok(m) => m,
        Err(code) => {
            store::delete(number);
            let _ = ctx.reply_ephemeral(format!(
                "I couldn't post the giveaway there ({code}): check that I can see that channel, \
                 send messages and embed links in it."
            ));
            return;
        }
    };
    g.message = message;
    if let Err(code) = store::save(&g) {
        log_info!("card of #{number} not saved: {code}");
    }
    lifecycle::arm_end(bot, &g);
    bot.cards.entry(number).or_default().last_ms = Some(crate::now_ms());
    if !here {
        let place = g
            .channel_name
            .as_deref()
            .map_or_else(|| "the channel you picked".to_owned(), |n| format!("#{n}"));
        let _ = ctx.reply_ephemeral(format!(
            "🎁 Giveaway #{number} is up in {place}. It ends {}.",
            duration::until(secs)
        ));
    }
}
