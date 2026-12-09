//! What happens in the voice channel during a recitation: more audio when the buffer runs low,
//! leaving once the last aya has played, and stopping when everyone else has left.

use zaun_bot::prelude::*;
use zaun_bot::voice::VoiceEvent;

use crate::QuranBot;

pub fn handle(bot: &mut QuranBot, event: VoiceEvent) {
    match event {
        VoiceEvent::AudioLow(_) => {
            if let Some(r) = bot.recital.as_mut()
                && let Err(why) = r.fill()
            {
                log_info!("recitation stopped: {why}");
                bot.stop_reciting();
            }
        }
        VoiceEvent::AudioClosed => {
            if bot.recital.as_ref().is_some_and(|r| r.closing) {
                bot.recital = None;
                Voice::leave();
            }
        }
        // Nobody is listening any more.
        VoiceEvent::MemberLeft(_) if Voice::state().participants.is_empty() => {
            bot.stop_reciting();
        }
        VoiceEvent::Ended(_) => bot.recital = None,
        _ => {}
    }
}
