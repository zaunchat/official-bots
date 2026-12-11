//! `/verify log [channel]`: where the staff log goes (members verified, out of tries or kicked,
//! raid mode on and off); empty turns it off.

use zaun_bot::prelude::*;

use crate::Verify;

pub fn run(bot: &mut Verify, _: &Context, command: &CommandInteraction) -> Result {
    let mut s = bot.db.settings();
    s.log = command.option("channel").id().ok().map(str::to_owned);
    bot.db.save_settings(&s)?;
    let answer = match &s.log {
        Some(c) => format!("The staff log goes to {}.", mention::channel(c)),
        None => "The staff log is off.".to_owned(),
    };
    super::tell(command, answer)
}
