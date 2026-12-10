//! **Enter** on a giveaway's card (`e:<number>`): enters whoever pressed it, if they may (not
//! the host when the host chose not to take part, not a bot, and with the role when the
//! giveaway asks for one). The answer, only for them, has a button to leave again. The card's
//! count follows within a few seconds.

use zaun_bot::prelude::*;

use crate::model::{Entered, Member};
use crate::{Giveaways, lifecycle, now, render, store};

/// What the button's `custom_id` starts with.
pub const PREFIX: &str = "e:";

/// The `custom_id` of giveaway `number`'s **Enter** button.
pub fn custom_id(number: u32) -> String {
    format!("{PREFIX}{number}")
}

pub fn run(bot: &mut Giveaways, ctx: &Context, number: u32) {
    let Some(mut g) = store::load(number) else {
        let _ = ctx.reply_ephemeral("This giveaway is over.");
        return;
    };
    if g.is_running() && now() >= g.ends_at {
        let _ = ctx.reply_ephemeral("This giveaway is ending: the winners are being drawn.");
        return;
    }
    let mut entrants = store::entrants(number);
    let member = Member {
        id: &ctx.member.member_id,
        name: &ctx.member.display_name,
        roles: &ctx.member.role_ids,
        is_bot: ctx.member.bot_id.is_some(),
    };
    match g.enter(&mut entrants, &member) {
        Err(why) => {
            let _ = ctx.reply_ephemeral(why.say());
        }
        Ok(Entered::Already) => {
            let _ = ctx.reply(render::entered(&g, true));
        }
        Ok(Entered::New) => {
            let saved = store::save_entrants(number, &entrants).and_then(|()| store::save(&g));
            if let Err(code) = saved {
                log_info!("entry in #{number} not saved: {code}");
                let _ = ctx.reply_ephemeral(
                    "I couldn't record your entry (my storage is full). Try again later, or \
                     tell whoever runs the giveaway.",
                );
                return;
            }
            let _ = ctx.reply(render::entered(&g, false));
            lifecycle::touch_card(bot, number);
        }
    }
}
