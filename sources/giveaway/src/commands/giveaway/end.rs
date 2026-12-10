//! `/giveaway end id`: ends a running giveaway now. The winners are drawn, shown on its card
//! and announced in its channel, as at its deadline.

use zaun_bot::prelude::*;

use crate::model::Outcome;
use crate::{Giveaways, lifecycle, render, store};

pub fn run(bot: &mut Giveaways, ctx: &Context, command: &CommandData) {
    let Some(number) = super::number(command) else {
        let _ = ctx.reply_ephemeral("Give the giveaway's number, like `/giveaway end id: 3`.");
        return;
    };
    match store::load(number) {
        None => {
            let _ = ctx.reply_ephemeral(lifecycle::missing(number));
        }
        Some(g) if !g.is_running() => {
            let _ = ctx.reply_ephemeral(format!(
                "Giveaway #{number} has ended already. `/giveaway reroll` draws new winners."
            ));
        }
        Some(_) => {
            let answer = match lifecycle::finish(bot, number) {
                Some((g, Outcome::Won(won))) => format!(
                    "Giveaway #{number} for **{}** has ended: {} drawn and announced.",
                    g.prize,
                    render::winners(won.len())
                ),
                Some((_, _)) => {
                    format!("Giveaway #{number} has ended, with no winner (see its channel).")
                }
                None => lifecycle::missing(number),
            };
            let _ = ctx.reply_ephemeral(answer);
        }
    }
}
