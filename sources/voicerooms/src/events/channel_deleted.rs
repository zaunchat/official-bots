//! A channel was deleted (by the staff, or the bot lost sight of it): a room the bot made is
//! forgotten, and a hub stops being one.

use crate::VoiceRooms;

pub fn handle(bot: &mut VoiceRooms, channel: &str) {
    if bot.room(channel).is_some() {
        bot.forget(channel);
    }
    let mut settings = bot.db.settings();
    let before = settings.hubs.len();
    settings.hubs.retain(|h| h.channel != channel);
    if settings.hubs.len() != before
        && let Err(e) = bot.db.save_settings(&settings)
    {
        zaun_bot::Log.warn(format!("hub {channel} not removed: {}", e.code));
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::kv::Memory;

    use super::*;
    use crate::model::Room;
    use crate::testkit::*;

    #[test]
    fn deleted_rooms_and_hubs_are_forgotten() {
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, None);
        bot.save(Room::new("R1", "SAM", HUB, 0));
        handle(&mut bot, "R1");
        assert!(bot.room("R1").is_none());
        assert_eq!(bot.db.settings().hubs.len(), 1);
        handle(&mut bot, HUB);
        assert!(bot.db.settings().hubs.is_empty());
        handle(&mut bot, "SOMETHING-ELSE");
    }
}
