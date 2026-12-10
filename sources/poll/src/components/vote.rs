//! An option's button (`v:<poll>:<option>`): votes for that option, moves the member's vote
//! to it, or takes the vote back when it was already there. The counts update in place; if
//! the message can't be edited, the member is told privately that the vote counted.

use zaun_bot::custom_id::Args;
use zaun_bot::framework::HandlerResult;
use zaun_bot::prelude::*;

use crate::model::Vote;
use crate::{PollBot, render, store};

/// The button's route: its `custom_id` is `v:<poll>:<option>`.
pub const NAME: &str = "v";

/// The `custom_id` of option `index`'s button in poll `poll_id`.
pub fn custom_id(poll_id: &str, index: usize) -> String {
    format!("{NAME}:{poll_id}:{index}")
}

/// Reads `<poll>:<option>`, the `custom_id` after `v:`. The option is after the last colon,
/// so a poll id may hold colons.
fn parse(rest: &str) -> Option<(&str, usize)> {
    let (poll_id, index) = rest.rsplit_once(':')?;
    Some((poll_id, index.parse().ok()?))
}

/// `args` is the `custom_id` after `v:`.
pub fn run(_: &mut PollBot, ctx: &Context, _: &ComponentData, mut args: Args) -> HandlerResult {
    let Some((poll_id, index)) = args.rest().and_then(parse) else {
        return Ok(());
    };
    let mut poll = store::load(poll_id).ok_or("This poll is closed.")?;
    let Some(vote) = poll.vote(&ctx.member.member_id, index) else {
        return Ok(());
    };
    store::save(poll_id, &poll)
        .map_err(|_| "I couldn't record your vote. Try again in a moment.")?;
    if ctx
        .update_message(render::poll(poll_id, &poll, false))
        .is_err()
    {
        let note = match vote {
            Vote::Withdrawn => "Your vote was taken back.",
            Vote::Cast | Vote::Changed => "Your vote is in.",
        };
        let _ = ctx.reply_ephemeral(note);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_ids_read_back() {
        let id = custom_id("a:b", 7);
        assert_eq!(id, "v:a:b:7");
        assert_eq!(id.strip_prefix("v:").and_then(parse), Some(("a:b", 7)));
        assert_eq!(parse("abc"), None);
        assert_eq!(parse("abc:x"), None);
    }
}
