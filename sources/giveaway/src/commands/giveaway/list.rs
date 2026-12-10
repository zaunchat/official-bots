//! `/giveaway list`: the giveaways running in this community, and those that ended in the last
//! 7 days (which can still be rerolled), with their numbers.

use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use crate::{Giveaways, now, render, store};

pub fn run(_: &mut Giveaways, ctx: &Context, _: &CommandData) -> HandlerResult {
    let all = store::all();
    let t = now();
    let running: Vec<String> = all
        .iter()
        .filter(|g| g.is_running())
        .map(|g| format!("• {}", render::line(g, t)))
        .collect();
    let ended: Vec<String> = all
        .iter()
        .rev()
        .filter(|g| !g.is_running())
        .map(|g| format!("• {}", render::line(g, t)))
        .collect();
    if running.is_empty() && ended.is_empty() {
        let _ = ctx.reply_ephemeral("No giveaways right now. Start one with `/giveaway start`.");
        return Ok(());
    }
    let mut text = String::new();
    if running.is_empty() {
        text.push_str("No giveaway is running.");
    } else {
        text.push_str(&format!("**Running**\n{}", running.join("\n")));
    }
    if !ended.is_empty() {
        text.push_str(&format!(
            "\n\n**Ended** (can be rerolled for 7 days)\n{}",
            ended.join("\n")
        ));
    }
    let _ = ctx.reply_ephemeral(text);
    Ok(())
}
