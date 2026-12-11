//! **Enter** on a giveaway's card (`e:<number>`): enters whoever pressed it, if they may (not
//! the host when the host chose not to take part, not a bot, and with the role when the
//! giveaway asks for one). The answer, only for them, has a button to leave again. The card's
//! count follows within a few seconds.

use zaun_bot::custom_id::Args;
use zaun_bot::framework::ensure;
use zaun_bot::prelude::*;

use crate::model::{Entered, Member};
use crate::{Giveaways, lifecycle, now, render, store};

/// The button's name, before the `:` of its `custom_id`.
pub const NAME: &str = "e";

/// The `custom_id` of giveaway `number`'s **Enter** button.
pub fn custom_id(number: u32) -> String {
    format!("{NAME}:{number}")
}

pub fn run(
    bot: &mut Giveaways,
    _: &Context,
    click: &ComponentInteraction,
    args: Args<'_>,
) -> Result {
    let Some(number) = super::number(args) else {
        return Ok(());
    };
    let mut g = store::load(number).ok_or("This giveaway is over.")?;
    ensure(
        !(g.is_running() && now() >= g.ends_at),
        "This giveaway is ending: the winners are being drawn.",
    )?;
    let mut entrants = store::entrants(number);
    let member = Member {
        id: &click.member().member_id,
        name: &click.member().display_name,
        roles: &click.member().role_ids,
        is_bot: click.member().bot_id.is_some(),
    };
    match g.enter(&mut entrants, &member).map_err(|why| why.say())? {
        Entered::Already => {
            let _ = click.reply(render::entered(&g, true));
        }
        Entered::New => {
            let saved = store::save_entrants(number, &entrants).and_then(|()| store::save(&g));
            saved.map_err(|code| {
                log_info!("entry in #{number} not saved: {code}");
                "I couldn't record your entry (my storage is full). Try again later, or tell \
                 whoever runs the giveaway."
            })?;
            let _ = click.reply(render::entered(&g, false));
            lifecycle::touch_card(bot, number);
        }
    }
    Ok(())
}
