//! `/verify kick minutes`: members who joined and haven't verified after `minutes` are kicked
//! (they may come back and try again); 0 turns it off and calls off the kicks already waiting.
//! It applies to members who join from now on.

use zaun_bot::prelude::*;

use crate::{Verify, verifying};

pub fn run(bot: &mut Verify, _: &Context, command: &CommandInteraction) -> Result {
    let minutes = command
        .get::<i64>("minutes")
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0);
    let mut s = bot.db.settings();
    if minutes == 0 {
        s.kick_after_min = None;
        bot.db.save_settings(&s)?;
        for (name, _, _) in bot.timers.pending().unwrap_or_default() {
            if name.starts_with(&verifying::kick_timer("")) {
                let _ = bot.timers.cancel(&name);
            }
        }
        return super::tell(command, "Nobody is kicked for not verifying.");
    }
    s.kick_after_min = Some(minutes.max(1));
    bot.db.save_settings(&s)?;
    super::tell(
        command,
        format!(
            "Members who join from now on and haven't verified after {minutes} minutes are \
             kicked (they may join again). I need Kick Members, and my role above theirs."
        ),
    )
}
