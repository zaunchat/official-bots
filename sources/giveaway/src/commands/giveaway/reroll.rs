//! `/giveaway reroll id [count]`: draws new winners of an ended giveaway, among those who
//! entered and haven't won it yet (say, when a winner doesn't answer), and announces them.

use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use crate::{Giveaways, lifecycle, render};

pub fn run(_: &mut Giveaways, ctx: &Context, command: &CommandData) -> HandlerResult {
    let number = super::number(command)
        .ok_or("Give the giveaway's number, like `/giveaway reroll id: 3`.")?;
    let count = command
        .get("count")
        .unwrap_or(1)
        .clamp(1, usize::from(crate::model::MAX_WINNERS));
    let (g, won) = lifecycle::reroll(number, count)?;
    let short = if won.len() < count {
        " (everyone else who entered has won already or can't win)"
    } else {
        ""
    };
    let _ = ctx.reply_ephemeral(format!(
        "Rerolled giveaway #{number} for **{}**: {} drawn and announced{short}.",
        g.prize,
        render::winners(won.len())
    ));
    Ok(())
}
