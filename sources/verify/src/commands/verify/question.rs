//! `/verify question question answers`: the question members answer (with the `question`
//! challenge, and on **Another kind of challenge**) and the answers accepted, compared without
//! capitals or extra spaces.

use zaun_bot::prelude::*;

use crate::{Verify, challenge};

pub fn run(bot: &mut Verify, _: &Context, command: &CommandInteraction) -> Result {
    let question = command.get::<String>("question").unwrap_or_default();
    let question = question.trim();
    let answers = challenge::parse_answers(&command.get::<String>("answers").unwrap_or_default());
    if question.is_empty() || answers.is_empty() {
        return Err("Give a question and at least one accepted answer.".into());
    }
    let mut s = bot.db.settings();
    s.question = Some(question.to_owned());
    s.answers = answers;
    bot.db.save_settings(&s)?;
    super::tell(
        command,
        format!(
            "The question is set, with {} accepted. **Another kind of challenge** asks it too.",
            zaun_bot::text::plural(s.answers.len(), "answer", "answers")
        ),
    )
}
