//! The daily aya's timer: when it fires, today's aya is posted in the channel `/quran-daily`
//! picked (once a day, at the hour picked), and the timer is set again for the next one.

use zaun_bot::ChannelHandle;
use zaun_bot::prelude::*;
use zaun_bot::raw::timers;
use zaun_bot::time::now_ms;

use crate::QuranBot;
use crate::api;
use crate::daily::aya_of_day;
use crate::suras::chapter;
use crate::text::{Show, ayat_embed};

/// The tag of the daily aya's timer.
const DAILY_TAG: &str = "daily";
const DAY_MS: u64 = 86_400_000;
const HOUR_MS: u64 = 3_600_000;

pub fn handle(bot: &mut QuranBot, tag: &str) {
    if tag == DAILY_TAG {
        bot.timer = None;
        tick(bot);
    }
}

/// Posts today's aya if it is due and not posted yet, then sets the timer for the next. Also
/// called when the bot starts (timers do not survive a restart) and after `/quran-daily`.
pub fn tick(bot: &mut QuranBot) {
    if let Some(t) = bot.timer.take() {
        timers::cancel(t);
    }
    let Some(channel) = bot.daily.channel.clone() else {
        return;
    };
    let at = now_ms();
    let today = at / DAY_MS;
    let due = today * DAY_MS + u64::from(bot.daily.hour) * HOUR_MS;
    if at >= due && bot.daily.last_day != Some(today) {
        let (s, n) = aya_of_day(today);
        match (chapter(s), api::verses(s, n, n)) {
            (Some(c), Ok(v)) => {
                let body = CreateMessage::new()
                    .content("**The aya of the day**")
                    .embed(ayat_embed(c, &v, Show::Both))
                    .silent();
                match ChannelHandle::new(channel).send(body) {
                    Ok(_) => {
                        bot.daily.last_day = Some(today);
                        if let Err(code) = bot.save() {
                            log_info!("daily state not saved: {code}");
                        }
                    }
                    Err(e) => log_info!("daily aya not posted: {}", e.code),
                }
            }
            (_, Err(e)) => log_info!("daily aya not fetched: {}", e.say()),
            (None, _) => {}
        }
    }
    // Tomorrow's, or a retry in an hour when today's could not be posted.
    let next = if at < due {
        due
    } else if bot.daily.last_day == Some(today) {
        due + DAY_MS
    } else {
        at + HOUR_MS
    };
    match timers::after(next.saturating_sub(at).max(1000), DAILY_TAG) {
        Ok(id) => bot.timer = Some(id),
        Err(e) => log_info!("no daily timer: {}", e.code),
    }
}
