//! `/voicerooms settings [template] [empty-seconds] [wait-seconds] [cooldown-seconds]
//! [notice-channel] [no-notice]`: changes what is given, then shows them all.

use zaun_bot::prelude::*;

use super::tell;
use crate::VoiceRooms;
use crate::model::{COOLDOWN, GRACE, RESERVE, seconds};

pub fn run(bot: &mut VoiceRooms, _: &Context, command: &CommandInteraction) -> Result {
    let mut s = bot.db.settings();
    if let Ok(t) = command.option("template").string() {
        let t = t.trim();
        if !t.is_empty() {
            t.clone_into(&mut s.template);
        }
    }
    if let Some(v) = command.get::<i64>("empty-seconds") {
        s.grace_s = seconds(Some(v), GRACE);
    }
    if let Some(v) = command.get::<i64>("wait-seconds") {
        s.reserve_s = seconds(Some(v), RESERVE);
    }
    if let Some(v) = command.get::<i64>("cooldown-seconds") {
        s.cooldown_s = seconds(Some(v), COOLDOWN);
    }
    if let Ok(id) = command.option("notice-channel").id() {
        s.notice = Some(id.to_owned());
    }
    if command.get::<bool>("no-notice") == Some(true) {
        s.notice = None;
    }
    bot.db
        .save_settings(&s)
        .map_err(|_| "I couldn't save that (my storage is full or not granted).")?;
    tell(command, crate::text::settings(&s));
    Ok(())
}
