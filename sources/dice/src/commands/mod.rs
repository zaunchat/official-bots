//! The slash commands. Each file holds one command: its definition (`definition`) and what it
//! does (`run`). To add a command, add a file and list it in both functions below.
//!
//! Also here: the host's random numbers, and the two ways a command answers.

mod choose;
mod flip;
mod number;
mod roll;

use zaun_bot::prelude::*;

/// Every command the bot offers; the host shows them in the command picker.
pub fn all() -> Vec<ApplicationCommand> {
    vec![
        roll::definition(),
        flip::definition(),
        choose::definition(),
        number::definition(),
    ]
}

/// Runs the command a member used.
pub fn run(ctx: &Context, command: &CommandData) {
    match command.name.as_str() {
        roll::NAME => roll::run(ctx, command),
        flip::NAME => flip::run(ctx),
        choose::NAME => choose::run(ctx, command),
        number::NAME => number::run(ctx, command),
        _ => {}
    }
}

/// Random numbers from the host (WASI random).
pub struct HostRandom;

impl crate::roll::Random for HostRandom {
    fn next_u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        // The host always provides randomness; if it ever fails, the roll is still answered.
        let _ = getrandom::fill(&mut b);
        u64::from_le_bytes(b)
    }
}

/// Answers in the channel, for everyone to see.
pub fn answer(ctx: &Context, text: String) {
    let _ = ctx.reply(Reply::new().content(text));
}

/// Says why the command can't be done, only to whoever used it.
pub fn refuse(ctx: &Context, why: &str) {
    let _ = ctx.reply_ephemeral(why.to_owned());
}
