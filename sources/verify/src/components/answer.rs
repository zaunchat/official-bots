//! The answer form (`m:<member>`): the code from a picture, or the answer to the staff's
//! question. The answer is judged and the member told, only them, how it went.

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;

use crate::Verify;
use crate::verifying::{self, Answer};

/// The form's name, before the `:` of its `custom_id`.
pub const NAME: &str = "m";

/// The text field's id.
pub const FIELD: &str = "answer";

/// The `custom_id` of member `id`'s form.
#[must_use]
pub fn custom_id(id: &str) -> String {
    format!("{NAME}:{id}")
}

/// The form for the picture's code.
#[must_use]
pub fn code_form(id: &str) -> CreateModal {
    CreateModal::new(custom_id(id), "Enter the code").input(
        "The letters and digits in the picture",
        CreateInputText::short(FIELD)
            .length(1, 20)
            .required(true)
            .placeholder("For example AC3K9"),
    )
}

/// The form for the staff's question.
#[must_use]
pub fn question_form(id: &str, question: &str) -> CreateModal {
    CreateModal::new(custom_id(id), "A question before you join in")
        .text(question)
        .input(
            "Your answer",
            CreateInputText::short(FIELD).length(1, 100).required(true),
        )
}

pub fn run(bot: &mut Verify, ctx: &Context, form: &ModalInteraction, args: Args<'_>) -> Result {
    let Some(owner) = super::owner(args) else {
        return Ok(());
    };
    let given = form.value(FIELD).unwrap_or_default();
    let result = verifying::answer(bot, ctx, form.member(), owner, given);
    if matches!(result, Answer::NotYours) {
        return Err(result.say().into());
    }
    form.reply(CreateReply::new().content(result.say()).ephemeral(true))?;
    Ok(())
}
