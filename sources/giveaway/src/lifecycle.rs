//! The host side of a giveaway's life, shared by the commands, the buttons and the timers:
//! arming its end, keeping its card up to date, ending it with a draw, rerolling and
//! cancelling it, and forgetting old ones.

use zaun_bot::prelude::*;
use zaun_bot::{community, messages, timers};

use crate::draw::HostRandom;
use crate::model::{self, Giveaway, Outcome, Refresh};
use crate::{Giveaways, now, now_ms, render, store};

/// The tag of giveaway `number`'s end timer.
pub fn end_tag(number: u32) -> String {
    format!("end:{number}")
}

/// The tag of the timer that updates giveaway `number`'s card.
pub fn card_tag(number: u32) -> String {
    format!("card:{number}")
}

/// At most this many members are looked up when drawing (each is one host call); past it,
/// whoever is drawn wins as they entered.
const LOOKUPS: usize = 60;

/// Arms the timer that ends `g` at its deadline, replacing one armed before. A deadline that
/// passed while the bot was stopped ends it in a second.
pub fn arm_end(bot: &mut Giveaways, g: &Giveaway) {
    if let Some(old) = bot.ends.remove(&g.number) {
        timers::cancel(old);
    }
    let ms = g.ends_at.saturating_sub(now()).max(1).saturating_mul(1000);
    match timers::after(ms, &end_tag(g.number)) {
        Ok(id) => {
            bot.ends.insert(g.number, id);
        }
        Err(e) => log_info!("giveaway #{} not armed: {}", g.number, e.code),
    }
}

/// When the bot starts: arms every running giveaway's end, brings its card up to date (an
/// update may have been on its way when the bot stopped) and forgets old ended ones.
pub fn start(bot: &mut Giveaways) {
    let all = store::all();
    for g in all.iter().filter(|g| g.is_running()) {
        arm_end(bot, g);
        edit_card(bot, g.number);
    }
    forget_old(&all);
}

/// Deletes the ended giveaways that are too old or too many (`model::to_forget`).
fn forget_old(all: &[Giveaway]) {
    for number in model::to_forget(all, now()) {
        store::delete(number);
    }
}

/// An entry changed: updates the card's count now, or after a few seconds when it was just
/// updated (one edit for a rush of entries).
pub fn touch_card(bot: &mut Giveaways, number: u32) {
    let card = bot.cards.entry(number).or_default();
    match model::refresh(now_ms(), card.last_ms, card.timer.is_some()) {
        Refresh::Pending => {}
        Refresh::After(ms) => match timers::after(ms, &card_tag(number)) {
            Ok(id) => card.timer = Some(id),
            Err(e) => log_info!("card of #{number} not scheduled: {}", e.code),
        },
        Refresh::Now => edit_card(bot, number),
    }
}

/// Edits a running giveaway's card to show its count and time left now.
pub fn edit_card(bot: &mut Giveaways, number: u32) {
    let card = bot.cards.entry(number).or_default();
    card.timer = None;
    card.last_ms = Some(now_ms());
    let Some(g) = store::load(number).filter(Giveaway::is_running) else {
        return;
    };
    if let Some(message) = &g.message
        && let Err(e) = messages::edit(&g.channel, message, &render::card(&g, now()).build())
    {
        log_info!("card of #{number} not updated: {}", e.code);
    }
}

/// Stops giveaway `number`'s timers.
fn disarm(bot: &mut Giveaways, number: u32) {
    if let Some(id) = bot.ends.remove(&number) {
        timers::cancel(id);
    }
    if let Some(id) = bot.cards.remove(&number).and_then(|c| c.timer) {
        timers::cancel(id);
    }
}

/// Whether `member` can still win `g`: still in the community, not a bot, and with the role
/// when it asks for one. A lookup the host refuses for another reason counts as yes (they
/// were checked when they entered).
fn still_eligible(g: &Giveaway) -> impl FnMut(&str) -> bool + use<> {
    let role = g.role.clone();
    let mut lookups = 0;
    move |member: &str| {
        if lookups >= LOOKUPS {
            return true;
        }
        lookups += 1;
        match community::get_member(member) {
            Ok(m) => m.bot_id.is_none() && role.as_ref().is_none_or(|r| m.role_ids.contains(r)),
            Err(e) => e.code != "NOT_FOUND",
        }
    }
}

/// Ends giveaway `number` now: draws, shows the winners on the card and announces them in its
/// channel. `None` when it doesn't exist or has ended already.
pub fn finish(bot: &mut Giveaways, number: u32) -> Option<(Giveaway, Outcome)> {
    disarm(bot, number);
    let mut g = store::load(number).filter(Giveaway::is_running)?;
    let entrants = store::entrants(number);
    let outcome = g.end(&entrants, now(), &mut HostRandom, still_eligible(&g));
    if let Err(code) = store::save(&g) {
        // Announced anyway: the draw happened. A restart would draw again, which is the lesser
        // harm than never ending.
        log_info!("ended giveaway #{number} not saved: {code}");
    }
    show(&g, &render::ended_card(&g, &entrants));
    announce(&g, &render::announcement(&g, &outcome));
    forget_old(&store::all());
    Some((g, outcome))
}

/// Draws `count` more winners of ended giveaway `number` and announces them.
///
/// # Errors
/// A sentence for whoever asked.
pub fn reroll(number: u32, count: usize) -> Result<(Giveaway, Vec<String>), String> {
    let mut g = store::load(number).ok_or_else(|| missing(number))?;
    if g.is_running() {
        return Err(format!(
            "Giveaway #{number} is still running. End it first with `/giveaway end`."
        ));
    }
    let entrants = store::entrants(number);
    let eligible = still_eligible(&g);
    match g.reroll(&entrants, count, &mut HostRandom, eligible) {
        Ok(Outcome::Won(won)) => {
            if let Err(code) = store::save(&g) {
                log_info!("reroll of #{number} not saved: {code}");
                return Err(
                    "I couldn't save the reroll (my storage is full or not granted). \
                            Nobody was announced."
                        .to_owned(),
                );
            }
            show(&g, &render::ended_card(&g, &entrants));
            announce(&g, &render::reroll_announcement(&g, &won));
            Ok((g, won))
        }
        Ok(Outcome::NoEntries) => Err(format!("Nobody entered giveaway #{number}.")),
        Ok(Outcome::NoneEligible) => Err(format!(
            "Nobody is left to draw in giveaway #{number}: everyone who entered has won, \
             left, or can't win any more."
        )),
        Err(_) => Err(format!("Giveaway #{number} is still running.")),
    }
}

/// Cancels running giveaway `number`: nobody wins, its card says so, and it is deleted.
///
/// # Errors
/// A sentence for whoever asked.
pub fn cancel(bot: &mut Giveaways, number: u32, by: &str) -> Result<Giveaway, String> {
    let g = store::load(number).ok_or_else(|| missing(number))?;
    if !g.is_running() {
        return Err(format!(
            "Giveaway #{number} has ended already; its winners stay. (It is forgotten after 7 \
             days.)"
        ));
    }
    disarm(bot, number);
    store::delete(number);
    show(&g, &render::cancelled_card(&g, by));
    Ok(g)
}

/// The answer when there is no giveaway `number`.
pub fn missing(number: u32) -> String {
    format!(
        "There's no giveaway #{number}. It may have been cancelled, or ended more than 7 days \
         ago. `/giveaway list` shows the ones there are."
    )
}

/// Replaces `g`'s card with `reply` (a card gone missing is left alone).
fn show(g: &Giveaway, reply: &Reply) {
    if let Some(message) = &g.message
        && let Err(e) = messages::edit(&g.channel, message, &reply.clone().build())
    {
        log_info!("card of #{} not changed: {}", g.number, e.code);
    }
}

/// Posts `reply` in `g`'s channel, as an answer to its card (or on its own, if the card is
/// gone).
fn announce(g: &Giveaway, reply: &Reply) {
    let body = reply.clone().build();
    let sent = messages::send(&g.channel, &body, g.message.as_deref())
        .or_else(|_| messages::send(&g.channel, &body, None));
    if let Err(e) = sent {
        log_info!("giveaway #{} not announced: {}", g.number, e.code);
    }
}
