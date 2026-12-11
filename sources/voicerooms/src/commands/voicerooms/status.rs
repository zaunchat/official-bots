//! `/voicerooms status`: the hubs, the settings and the rooms open now. `/voicerooms check`:
//! checks every room against who is in it now (as the bot does on every start).

use zaun_bot::prelude::*;

use super::tell;
use crate::VoiceRooms;
use crate::events::ready::reconcile;

pub fn run(bot: &mut VoiceRooms, _: &Context, command: &CommandInteraction) -> Result {
    let settings = bot.db.settings();
    let rooms = bot.rooms();
    tell(command, crate::text::status(&settings, &rooms));
    Ok(())
}

pub fn check(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    // Reading the member list can take a moment in a large community.
    let _ = command.defer_ephemeral();
    reconcile(bot, ctx);
    let rooms = bot.rooms();
    let empty = rooms.iter().filter(|r| r.occupants.is_empty()).count();
    let _ = command.edit_reply(format!(
        "Checked {} {}: {} empty, to be deleted after their grace.",
        rooms.len(),
        if rooms.len() == 1 { "room" } else { "rooms" },
        empty
    ));
    Ok(())
}
