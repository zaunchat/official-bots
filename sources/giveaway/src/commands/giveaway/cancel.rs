//! `/giveaway cancel id`: calls off a running giveaway. Nobody wins, its card says it was
//! cancelled, and everything about it is deleted.

use zaun_bot::prelude::*;

use crate::{Giveaways, lifecycle};

pub fn run(bot: &mut Giveaways, ctx: &Context, command: &CommandData) {
    let Some(number) = super::number(command) else {
        let _ = ctx.reply_ephemeral("Give the giveaway's number, like `/giveaway cancel id: 3`.");
        return;
    };
    let answer = match lifecycle::cancel(bot, number, &ctx.member.display_name) {
        Ok(g) => format!(
            "Giveaway #{number} for **{}** is cancelled. Nobody wins.",
            g.prize
        ),
        Err(why) => why,
    };
    let _ = ctx.reply_ephemeral(answer);
}
