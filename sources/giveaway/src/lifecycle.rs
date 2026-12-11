//! The host side of a giveaway's life, shared by the commands, the buttons and the timers:
//! arming its end, keeping its card up to date, ending it with a draw, rerolling and
//! cancelling it, and forgetting old ones.

use zaun_bot::ChannelHandle;
use zaun_bot::prelude::*;
// The card is edited by its id (`raw::messages::edit`: no object edits a message the bot
// knows only by id), and timers are the host's own (`raw::timers`): their `end:<n>` and
// `card:<n>` tags must keep firing for giveaways stored before the SDK's `Scheduler` existed.
use zaun_bot::raw::{messages, timers};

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
        match Context::current().community().members().fetch(member) {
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
    let outcome = g.end(&entrants, now(), &mut Rng::new(), still_eligible(&g));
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
    match g.reroll(&entrants, count, &mut Rng::new(), eligible) {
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
fn show(g: &Giveaway, reply: &CreateMessage) {
    if let Some(message) = &g.message
        && let Err(e) = messages::edit(&g.channel, message, &reply.clone().build())
    {
        log_info!("card of #{} not changed: {}", g.number, e.code);
    }
}

/// Posts `reply` in `g`'s channel, as an answer to its card (or on its own, if the card is
/// gone).
fn announce(g: &Giveaway, reply: &CreateMessage) {
    let channel = ChannelHandle::new(g.channel.as_str());
    let as_answer = match &g.message {
        Some(card) => reply.clone().reply_to(card.as_str()),
        None => reply.clone(),
    };
    let sent = channel
        .send(as_answer)
        .or_else(|_| channel.send(reply.clone()));
    if let Err(e) = sent {
        log_info!("giveaway #{} not announced: {}", g.number, e.code);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::testing;
    use zaun_bot::types::{HostError, Member};

    use super::*;
    use crate::model::Status;

    fn giveaway(message: Option<&str>) -> Giveaway {
        Giveaway {
            number: 3,
            prize: "A mug".to_owned(),
            winners: 1,
            channel: "C".to_owned(),
            channel_name: None,
            message: message.map(str::to_owned),
            host: "H".to_owned(),
            host_name: "Host".to_owned(),
            host_can_win: true,
            role: Some("R".to_owned()),
            role_name: None,
            started_at: 0,
            ends_at: 10,
            status: Status::Running,
            ended_at: None,
            entries: 0,
            drawn: Vec::new(),
            rerolled: Vec::new(),
        }
    }

    fn refused(code: &str) -> HostError {
        HostError {
            code: code.to_owned(),
            detail: None,
            retry_after_ms: None,
        }
    }

    /// The announcement answers the card; when that is refused (the card is gone), it goes to
    /// the channel on its own.
    #[test]
    fn announcements_answer_the_card_or_stand_alone() {
        testing::reset();
        testing::answer("messages.send", Err::<String, _>(refused("NOT_FOUND")));
        announce(
            &giveaway(Some("CARD")),
            &CreateMessage::new().content("won"),
        );
        let calls = testing::calls();
        assert_eq!(calls.len(), 2);
        assert!(calls.iter().all(|c| c.name == "messages.send"));
        assert_eq!(calls[0].args[0], "\"C\"");
        assert_eq!(calls[0].args[2], "Some(\"CARD\")");
        assert_eq!(calls[1].args[2], "None");

        testing::reset();
        announce(&giveaway(None), &CreateMessage::new().content("won"));
        let calls = testing::calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].args[2], "None");
    }

    fn member(bot: bool, roles: &[&str]) -> Member {
        Member {
            member_id: "M".to_owned(),
            display_name: "Sam".to_owned(),
            role_ids: roles.iter().map(|r| (*r).to_owned()).collect(),
            joined_at: 0,
            bot_id: bot.then(|| "B".to_owned()),
            voice_channel: None,
            status_text: None,
            status_emoji: None,
        }
    }

    /// A drawn member must still be here, a person, and hold the giveaway's role; a lookup
    /// refused for another reason than NOT_FOUND counts as yes.
    #[test]
    fn eligibility_is_looked_up_on_the_host() {
        testing::reset();
        let g = giveaway(None);
        let mut eligible = still_eligible(&g);
        for (answer, expected) in [
            (Ok(member(false, &["R"])), true),
            (Ok(member(false, &[])), false),
            (Ok(member(true, &["R"])), false),
            (Err(refused("NOT_FOUND")), false),
            (Err(refused("UNAVAILABLE")), true),
        ] {
            testing::answer("community.get_member", answer);
            assert_eq!(eligible("M"), expected);
        }
        assert_eq!(testing::call_names(), ["community.get_member"; 5]);
    }
}
