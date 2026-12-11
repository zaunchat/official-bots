//! `/giveaway cancel id`: calls off a running giveaway. Nobody wins, its card says it was
//! cancelled, and everything about it is deleted.

use zaun_bot::prelude::*;

use crate::{Giveaways, lifecycle};

pub fn run(bot: &mut Giveaways, _: &Context, command: &CommandInteraction) -> Result {
    let number = super::number(command)
        .ok_or("Give the giveaway's number, like `/giveaway cancel id: 3`.")?;
    let g = lifecycle::cancel(bot, number, &command.member().display_name)?;
    super::tell(
        command,
        format!(
            "Giveaway #{number} for **{}** is cancelled. Nobody wins.",
            g.prize
        ),
    );
    Ok(())
}
