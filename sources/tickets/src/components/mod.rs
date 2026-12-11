//! The buttons and the form, by `custom_id` (the [`Router`](zaun_bot::framework::Router) in
//! `commands` picks the handler by the name before the first `:`):
//!
//! - `tk-open:<type>`: a panel's button; shows the form `tk-form:<type>`, which opens the
//!   ticket. 1.0's panels have `open`, which opens the first type.
//! - In a ticket's channel: `tk-close:<n>` asks to confirm with `tk-close-yes:<n>`;
//!   `tk-claim:<n>`; once closed, `tk-reopen:<n>`, `tk-transcript:<n>` and `tk-delete:<n>`.
//! - 1.0's `claim:<n>` and `close:<n>` (on its staff cards and direct messages) say those
//!   tickets were closed when Tickets moved to channels.
//!
//! An id whose number doesn't read is ignored, as is any id no route names.

pub mod open;

use zaun_bot::custom_id::Args;
use zaun_bot::prelude::*;

use crate::{Tickets, tickets};

/// The buttons' ids: each name, and the id made from it.
pub mod ids {
    pub const OPEN: &str = "tk-open";
    pub const FORM: &str = "tk-form";
    pub const CLOSE: &str = "tk-close";
    pub const CLOSE_YES: &str = "tk-close-yes";
    pub const CLAIM: &str = "tk-claim";
    pub const REOPEN: &str = "tk-reopen";
    pub const TRANSCRIPT: &str = "tk-transcript";
    pub const DELETE: &str = "tk-delete";
    /// 1.0's panel button.
    pub const OLD_OPEN: &str = "open";
    /// 1.0's buttons on its staff cards and direct messages.
    pub const OLD_CLAIM: &str = "claim";
    pub const OLD_CLOSE: &str = "close";

    pub fn open(kind: &str) -> String {
        format!("{OPEN}:{kind}")
    }
    pub fn form(kind: &str) -> String {
        format!("{FORM}:{kind}")
    }
    pub fn close(n: u32) -> String {
        format!("{CLOSE}:{n}")
    }
    pub fn close_yes(n: u32) -> String {
        format!("{CLOSE_YES}:{n}")
    }
    pub fn claim(n: u32) -> String {
        format!("{CLAIM}:{n}")
    }
    pub fn reopen(n: u32) -> String {
        format!("{REOPEN}:{n}")
    }
    pub fn transcript(n: u32) -> String {
        format!("{TRANSCRIPT}:{n}")
    }
    pub fn delete(n: u32) -> String {
        format!("{DELETE}:{n}")
    }
}

/// The ticket number after an id's name: everything after it must read as one.
fn number(mut args: Args<'_>) -> Option<u32> {
    args.rest()?.parse().ok()
}

/// Close: asks to confirm.
pub fn ask_close(bot: &mut Tickets, _: &Context, c: &ComponentInteraction, a: Args) -> Result {
    number(a).map_or(Ok(()), |n| tickets::ask_close(bot, c.context(), n))
}

/// Close it: closes the ticket.
pub fn close(bot: &mut Tickets, _: &Context, c: &ComponentInteraction, a: Args) -> Result {
    number(a).map_or(Ok(()), |n| tickets::close(bot, c.context(), n, None))
}

/// Claim.
pub fn claim(bot: &mut Tickets, _: &Context, c: &ComponentInteraction, a: Args) -> Result {
    number(a).map_or(Ok(()), |n| tickets::claim(bot, c.context(), n))
}

/// Reopen.
pub fn reopen(bot: &mut Tickets, _: &Context, c: &ComponentInteraction, a: Args) -> Result {
    number(a).map_or(Ok(()), |n| tickets::reopen(bot, c.context(), n))
}

/// Transcript.
pub fn transcript(bot: &mut Tickets, _: &Context, c: &ComponentInteraction, a: Args) -> Result {
    number(a).map_or(Ok(()), |n| tickets::file_transcript(bot, c.context(), n))
}

/// Delete.
pub fn delete(bot: &mut Tickets, _: &Context, c: &ComponentInteraction, a: Args) -> Result {
    number(a).map_or(Ok(()), |n| tickets::delete(bot, c.context(), n))
}

/// 1.0's Claim and Close: those tickets closed in the move to channels.
pub fn old_ticket(_: &mut Tickets, _: &Context, c: &ComponentInteraction, a: Args) -> Result {
    if number(a).is_some() {
        let _ = c.reply(
            CreateReply::from(
                "This ticket was closed when Tickets moved to private ticket channels. Open a \
                 new one from the panel if you still need help.",
            )
            .ephemeral(true),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use zaun_bot::custom_id::split;

    use super::*;

    /// Read back as the router does: the name, then the number.
    fn read(id: &str) -> (&str, Option<u32>) {
        let (name, args) = split(id);
        (name, number(args))
    }

    #[test]
    fn ids_are_written_as_before_and_read_back() {
        assert_eq!(ids::open("support"), "tk-open:support");
        assert_eq!(ids::form("ban-appeal"), "tk-form:ban-appeal");
        assert_eq!(ids::close(42), "tk-close:42");
        assert_eq!(ids::close_yes(42), "tk-close-yes:42");
        assert_eq!(ids::claim(7), "tk-claim:7");
        assert_eq!(ids::reopen(7), "tk-reopen:7");
        assert_eq!(ids::transcript(7), "tk-transcript:7");
        assert_eq!(ids::delete(7), "tk-delete:7");
        assert_eq!(read(&ids::close_yes(42)), (ids::CLOSE_YES, Some(42)));
        assert_eq!(read(&ids::delete(7)), (ids::DELETE, Some(7)));
        assert_eq!(read("claim:3"), (ids::OLD_CLAIM, Some(3)));
        assert_eq!(read("open"), (ids::OLD_OPEN, None));
    }

    #[test]
    fn only_a_whole_number_is_a_ticket() {
        assert_eq!(read("tk-close"), ("tk-close", None));
        assert_eq!(read("tk-close:x"), ("tk-close", None));
        assert_eq!(read("tk-close:4:2"), ("tk-close", None));
        assert_eq!(read("tk-close:-1"), ("tk-close", None));
    }
}
