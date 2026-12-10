//! `/choose pizza, tacos, soup`: picks one of the choices and says it in the channel. Fewer
//! than two choices, or more than 100, is explained only to whoever asked.

use zaun_bot::framework::{HandlerResult, ensure};
use zaun_bot::prelude::*;
use zaun_bot::text;

use super::answer;
use crate::Dice;

pub const NAME: &str = "choose";

pub fn definition() -> SlashCommand {
    SlashCommand::new(NAME, "Pick one from a list").option(
        CommandOptionBuilder::string(
            "options",
            "Choices separated by commas, like pizza, tacos, soup",
        )
        .required()
        .length(1, 1000),
    )
}

pub fn run(_: &mut Dice, ctx: &Context, command: &CommandData) -> HandlerResult {
    let items = text::split_list(command.str("options").unwrap_or(""));
    let n = items.len();
    ensure(
        n > 0,
        "Give me something to choose from, like: pizza, tacos, soup.",
    )?;
    ensure(n > 1, "Give me at least two choices, separated by commas.")?;
    ensure(n <= 100, "That's more than 100 choices. Try fewer.")?;
    if let Some(pick) = Rng::new().pick(&items) {
        answer(ctx, format!("👉 **{pick}** (from {n} choices)"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use zaun_bot::text::split_list;

    #[test]
    fn lists_split_on_commas_or_bars() {
        assert_eq!(split_list("a, b ,, c"), ["a", "b", "c"]);
        assert_eq!(
            split_list("pizza, cheese | tacos"),
            ["pizza, cheese", "tacos"]
        );
    }
}
