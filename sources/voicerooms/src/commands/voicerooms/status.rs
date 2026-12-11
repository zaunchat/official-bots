//! `/voicerooms status`: the hubs, the setup check (what the bot lacks where, whom it can't
//! move), the settings and the rooms open now. `/voicerooms check`:
//! checks every room against who is in it now (as the bot does on every start), and says
//! what the setup check finds missing.

use zaun_bot::prelude::*;

use crate::events::ready::reconcile;
use crate::{VoiceRooms, setup};

pub fn run(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    // The setup check reads the host: a moment.
    let _ = command.defer_ephemeral();
    let settings = bot.db.settings();
    let rooms = bot.rooms();
    let report = setup::check(ctx, &settings.hubs, settings.notice.as_deref());
    let _ = command.edit_reply(crate::text::status(&settings, &rooms, &report));
    Ok(())
}

pub fn check(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
    // Reading the member list can take a moment in a large community.
    let _ = command.defer_ephemeral();
    reconcile(bot, ctx);
    let rooms = bot.rooms();
    let empty = rooms.iter().filter(|r| r.occupants.is_empty()).count();
    let settings = bot.db.settings();
    let report = setup::check(ctx, &settings.hubs, settings.notice.as_deref());
    let mut said = format!(
        "Checked {} {}: {} empty, to be deleted after their grace.",
        rooms.len(),
        if rooms.len() == 1 { "room" } else { "rooms" },
        empty
    );
    if !report.problems.is_empty() {
        said.push_str("\n\n**Setup check**\n");
        said.push_str(&crate::text::setup(&report, &settings));
    }
    let _ = command.edit_reply(said);
    Ok(())
}
