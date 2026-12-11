//! `/number min max`: a random whole number between the two, both included, said in the
//! channel. The two may be given in either order.

use zaun_bot::prelude::*;

use super::answer;
use crate::Dice;

pub const NAME: &str = "number";

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "A random whole number between two numbers")
        .option(CreateCommandOption::integer("min", "The smallest number").required())
        .option(CreateCommandOption::integer("max", "The largest number").required())
}

pub fn run(_: &mut Dice, _: &Context, command: &CommandInteraction) -> Result {
    let (Some(min), Some(max)) = (command.get::<i64>("min"), command.get::<i64>("max")) else {
        return Err("Give both a smallest and a largest number.".into());
    };
    let n = Rng::new().range(min, max);
    answer(
        command,
        format!("🔢 **{n}** (between {} and {})", min.min(max), min.max(max)),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use zaun_bot::Rng;

    #[test]
    fn between_covers_both_orders_and_the_full_range() {
        assert_eq!(Rng::seeded(9).range(5, 5), 5);
        let mut rng = Rng::seeded(0);
        for _ in 0..100 {
            assert!((1..=10).contains(&rng.range(10, 1)));
        }
        let _ = rng.range(i64::MIN, i64::MAX);
    }
}
