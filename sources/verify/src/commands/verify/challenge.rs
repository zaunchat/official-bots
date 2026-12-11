//! `/verify challenge kind`: what **Verify** asks for from now on. Challenges already open stay
//! as they are.

use zaun_bot::prelude::*;

use crate::Verify;
use crate::challenge::Kind;

pub fn run(bot: &mut Verify, _: &Context, command: &CommandInteraction) -> Result {
    let kind = command
        .get::<String>("kind")
        .as_deref()
        .and_then(Kind::parse)
        .ok_or("Pick one of the challenges offered.")?;
    let mut s = bot.db.settings();
    s.challenge = kind;
    bot.db.save_settings(&s)?;
    let mut answer = format!("**Verify** now asks for {}.", kind.describe());
    if kind == Kind::Question && !s.has_question() {
        answer.push_str(
            " Set the question with `/verify question`; until then members pick the named \
             picture.",
        );
    }
    super::tell(command, answer)
}
