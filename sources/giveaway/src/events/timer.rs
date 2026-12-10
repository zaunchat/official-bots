//! A timer fired. `end:<number>`: the giveaway's deadline came, so it ends, the winners are
//! drawn and announced. `card:<number>`: its card shows the entry count again (entries update
//! it at most every few seconds).

use crate::{Giveaways, lifecycle};

pub fn handle(bot: &mut Giveaways, tag: &str) {
    if let Some(number) = tag.strip_prefix("end:").and_then(|n| n.parse().ok()) {
        bot.ends.remove(&number);
        lifecycle::finish(bot, number);
    } else if let Some(number) = tag.strip_prefix("card:").and_then(|n| n.parse().ok()) {
        lifecycle::edit_card(bot, number);
    }
}
