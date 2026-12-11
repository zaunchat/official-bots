//! **Enter the code** under a picture (`c:<member>`): opens the form to type the code, for the
//! member the picture is for only.

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;

use crate::Verify;
use crate::components::answer;
use crate::verifying::Answer;

/// The button's name, before the `:` of its `custom_id`.
pub const NAME: &str = "c";

/// The `custom_id` of member `id`'s **Enter the code**.
#[must_use]
pub fn custom_id(id: &str) -> String {
    format!("{NAME}:{id}")
}

pub fn run(bot: &mut Verify, _: &Context, click: &ComponentInteraction, args: Args<'_>) -> Result {
    let Some(owner) = super::owner(args) else {
        return Ok(());
    };
    if click.member().member_id != owner {
        return Err(Answer::NotYours.say().into());
    }
    if bot.db.pending(owner).is_none() {
        return Err(Answer::NoChallenge.say().into());
    }
    click.show_modal(answer::code_form(owner))?;
    Ok(())
}
