//! `/giveaway reroll id [count]`: draws new winners of an ended giveaway, among those who
//! entered and haven't won it yet (say, when a winner doesn't answer), and announces them.

use zaun_bot::prelude::*;

use crate::{lifecycle, render};

pub fn run(ctx: &Context, command: &CommandData) {
    let Some(number) = super::number(command) else {
        let _ = ctx.reply_ephemeral("Give the giveaway's number, like `/giveaway reroll id: 3`.");
        return;
    };
    let count = command
        .int("count")
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(1)
        .clamp(1, usize::from(crate::model::MAX_WINNERS));
    let answer = match lifecycle::reroll(number, count) {
        Ok((g, won)) => {
            let short = if won.len() < count {
                " (everyone else who entered has won already or can't win)"
            } else {
                ""
            };
            format!(
                "Rerolled giveaway #{number} for **{}**: {} drawn and announced{short}.",
                g.prize,
                render::winners(won.len())
            )
        }
        Err(why) => why,
    };
    let _ = ctx.reply_ephemeral(answer);
}
