//! A picture-pick button (`p:<member>:<thing>`): the member presses the thing named. Each
//! button shows the picture and its word, so a screen reader reads it out. Right: verified.
//! Wrong: a new set to pick from, until the tries run out.

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;

use crate::Verify;
use crate::challenge::{self, Pick};
use crate::verifying::{self, Answer};

/// The button's name, before the `:` of its `custom_id`.
pub const NAME: &str = "p";

/// The `custom_id` of member `id`'s button for `thing`.
#[must_use]
pub fn custom_id(id: &str, thing: &str) -> String {
    format!("{NAME}:{id}:{thing}")
}

/// The pick for member `id`: what to press and the buttons, five to a row, only for them.
#[must_use]
pub fn message(id: &str, pick: &Pick, note: Option<&str>) -> CreateReply {
    let ask = format!("Press the **{}**.", pick.answer);
    let content = match note {
        Some(n) => format!("{n}\n{ask}"),
        None => ask,
    };
    let mut reply = CreateReply::new().content(content).ephemeral(true);
    for row in pick.shown.chunks(5) {
        reply = reply.row(CreateActionRow::buttons(row.iter().map(|(emoji, word)| {
            CreateButton::secondary(custom_id(id, word), *word).emoji(*emoji)
        })));
    }
    reply
}

pub fn run(
    bot: &mut Verify,
    ctx: &Context,
    click: &ComponentInteraction,
    mut args: Args<'_>,
) -> Result {
    let (Some(owner), Some(thing)) = (args.next(), args.next()) else {
        return Ok(());
    };
    let result = verifying::answer(bot, ctx, click.member(), owner, thing);
    if let Answer::Left(_) = result
        && let Some(mut pending) = bot.db.pending(owner)
    {
        let shown = challenge::things_shown(bot.raid_on());
        let p = challenge::new_pick(&mut bot.rng, shown);
        pending.answer = p.answer.to_owned();
        bot.db.save_pending(owner, &pending)?;
        click.update(message(owner, &p, Some(&result.say())))?;
        return Ok(());
    }
    if result == Answer::NotYours {
        return Err(result.say().into());
    }
    click.update(CreateMessage::new().content(result.say()))?;
    Ok(())
}
