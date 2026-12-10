//! The cancel menu under the `/reminders` list: cancels the reminder picked, then shows the
//! list again in its place. Only a reminder of the member who picked it can be cancelled.

use zaun_bot::custom_id::Args;
use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use crate::commands::reminders;
use crate::{Reminders, store};

/// The menu's `custom_id`.
pub const ID: &str = "cancel";

pub fn run(
    bot: &mut Reminders,
    ctx: &Context,
    component: &ComponentData,
    _: Args<'_>,
) -> HandlerResult {
    for key in &component.values {
        // Only a reminder of the member who clicked can be cancelled.
        if key.starts_with(store::PREFIX)
            && store::load(key).is_some_and(|r| r.member == ctx.member.member_id)
        {
            bot.cancel(key);
        }
    }
    let _ = ctx.update_message(reminders::list(&ctx.member.member_id));
    Ok(())
}
