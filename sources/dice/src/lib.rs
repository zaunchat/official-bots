//! Dice: `/roll`, `/flip`, `/choose` and `/number`. Needs no permission beyond answering the
//! command it is given, and stores nothing.

pub mod roll;

use zaun_bot::prelude::*;
use zaun_bot::types::OptionKind;

use roll::Random;

/// Random numbers from the host (WASI random).
struct HostRandom;

impl Random for HostRandom {
    fn next_u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        // The host always provides randomness; if it ever fails, the roll is still answered.
        let _ = getrandom::fill(&mut b);
        u64::from_le_bytes(b)
    }
}

#[derive(Default)]
struct Dice;

fn answer(ctx: &Context, text: String) {
    let _ = ctx.reply(Reply::new().content(text));
}

fn refuse(ctx: &Context, why: &str) {
    let _ = ctx.reply_ephemeral(why.to_owned());
}

impl Bot for Dice {
    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        vec![
            SlashCommand::new(
                "roll",
                "Roll dice, like 2d6+1 (a six-sided die if you leave it empty)",
            )
            .option(
                CommandOptionBuilder::new(
                    OptionKind::String,
                    "dice",
                    "Dice to roll, like d20, 2d6+1 or 3d8-2",
                )
                .length(1, 60),
            )
            .build(),
            SlashCommand::new("flip", "Flip a coin").build(),
            SlashCommand::new("choose", "Pick one from a list")
                .option(
                    CommandOptionBuilder::new(
                        OptionKind::String,
                        "options",
                        "Choices separated by commas, like pizza, tacos, soup",
                    )
                    .required()
                    .length(1, 1000),
                )
                .build(),
            SlashCommand::new("number", "A random whole number between two numbers")
                .option(
                    CommandOptionBuilder::new(OptionKind::Integer, "min", "The smallest number")
                        .required(),
                )
                .option(
                    CommandOptionBuilder::new(OptionKind::Integer, "max", "The largest number")
                        .required(),
                )
                .build(),
        ]
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        let rng = &mut HostRandom;
        match command.name.as_str() {
            "roll" => match roll::parse(command.str("dice").unwrap_or("")) {
                Ok(terms) => {
                    let (total, work) = roll::roll(&terms, rng);
                    answer(&ctx, format!("🎲 {work} = **{total}**"));
                }
                Err(why) => refuse(&ctx, &format!("I can't roll that: {why}.")),
            },
            "flip" => {
                let side = if rng.below(2) == 0 { "Heads" } else { "Tails" };
                answer(&ctx, format!("🪙 **{side}**"));
            }
            "choose" => {
                let items = roll::split_list(command.str("options").unwrap_or(""));
                match items.len() {
                    0 => refuse(
                        &ctx,
                        "Give me something to choose from, like: pizza, tacos, soup.",
                    ),
                    1 => refuse(&ctx, "Give me at least two choices, separated by commas."),
                    n if n > 100 => refuse(&ctx, "That's more than 100 choices. Try fewer."),
                    n => {
                        let pick = &items[rng.below(n as u64) as usize];
                        answer(&ctx, format!("👉 **{pick}** (from {n} choices)"));
                    }
                }
            }
            "number" => {
                let (Some(min), Some(max)) = (command.int("min"), command.int("max")) else {
                    return refuse(&ctx, "Give both a smallest and a largest number.");
                };
                let n = roll::between(min, max, rng);
                answer(
                    &ctx,
                    format!("🔢 **{n}** (between {} and {})", min.min(max), min.max(max)),
                );
            }
            _ => {}
        }
    }
}

export_bot!(Dice);
