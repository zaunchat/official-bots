//! A timer fired: the bot's notices that are due are deleted.

use crate::Counting;
use crate::notices::TIMER_TAG;

pub fn handle(bot: &mut Counting, tag: &str) {
    if tag == TIMER_TAG {
        bot.notices.delete_due();
    }
}
