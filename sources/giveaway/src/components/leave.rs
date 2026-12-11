//! **Leave giveaway** (`l:<number>`), under the answer to **Enter**: takes whoever pressed it
//! out of the giveaway, while it runs. The card's count follows within a few seconds.

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;

use crate::{Giveaways, lifecycle, store};

/// The button's name, before the `:` of its `custom_id`.
pub const NAME: &str = "l";

/// The `custom_id` of giveaway `number`'s **Leave giveaway** button.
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
    let Some(mut g) = store::load(number) else {
        let _ = click.update(CreateMessage::new().content("This giveaway is over."));
        return Ok(());
    };
    let mut entrants = store::entrants(number);
    match g.leave(&mut entrants, &click.member().member_id) {
        Err(why) => {
            let _ = click.update(CreateMessage::new().content(why.say()));
        }
        Ok(false) => {
            let _ = click
                .update(CreateMessage::new().content(format!("You're not in giveaway #{number}.")));
        }
        Ok(true) => {
            let saved = store::save_entrants(number, &entrants).and_then(|()| store::save(&g));
            saved.map_err(|code| {
                log_info!("leaving #{number} not saved: {code}");
                "I couldn't take you out. Try again in a moment."
            })?;
            let _ = click.update(CreateMessage::new().content(format!(
                "You left giveaway #{number} for **{}**. Press **Enter** on it to come back.",
                g.prize
            )));
            lifecycle::touch_card(bot, number);
        }
    }
    Ok(())
}
