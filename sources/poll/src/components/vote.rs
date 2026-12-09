//! An option's button (`v:<poll>:<option>`): votes for that option, moves the member's vote
//! to it, or takes the vote back when it was already there. The counts update in place; if
//! the message can't be edited, the member is told privately that the vote counted.

use zaun_bot::prelude::*;

use crate::model::Vote;
use crate::{render, store};

/// What the button's `custom_id` starts with.
pub const PREFIX: &str = "v:";

/// The `custom_id` of option `index`'s button in poll `poll_id`.
pub fn custom_id(poll_id: &str, index: usize) -> String {
    format!("{PREFIX}{poll_id}:{index}")
}

/// Reads `<poll>:<option>`, the `custom_id` after [`PREFIX`]. The option is after the last
/// colon, so a poll id may hold colons.
fn parse(rest: &str) -> Option<(&str, usize)> {
    let (poll_id, index) = rest.rsplit_once(':')?;
    Some((poll_id, index.parse().ok()?))
}

/// `rest` is the `custom_id` after [`PREFIX`].
pub fn run(ctx: &Context, rest: &str) {
    let Some((poll_id, index)) = parse(rest) else {
        return;
    };
    let Some(mut poll) = store::load(poll_id) else {
        let _ = ctx.reply_ephemeral("This poll is closed.");
        return;
    };
    let Some(vote) = poll.vote(&ctx.member.member_id, index) else {
        return;
    };
    if store::save(poll_id, &poll).is_err() {
        let _ = ctx.reply_ephemeral("I couldn't record your vote. Try again in a moment.");
        return;
    }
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_ids_read_back() {
        let id = custom_id("a:b", 7);
        assert_eq!(id, "v:a:b:7");
        assert_eq!(id.strip_prefix(PREFIX).and_then(parse), Some(("a:b", 7)));
        assert_eq!(parse("abc"), None);
        assert_eq!(parse("abc:x"), None);
    }
}
