//! The buttons and the form, by `custom_id`:
//!
//! - `tk-open:<type>`: a panel's button; shows the form `tk-form:<type>`, which opens the
//!   ticket. 1.0's panels have `open`, which opens the first type.
//! - In a ticket's channel: `tk-close:<n>` asks to confirm with `tk-close-yes:<n>`;
//!   `tk-claim:<n>`; once closed, `tk-reopen:<n>`, `tk-transcript:<n>` and `tk-delete:<n>`.
//! - 1.0's `claim:<n>` and `close:<n>` (on its staff cards and direct messages) say those
//!   tickets were closed when Tickets moved to channels.

pub mod open;

use zaun_bot::prelude::*;

use crate::{Tickets, tickets};

/// The buttons' ids.
pub mod ids {
    pub const OPEN: &str = "tk-open:";
    pub const FORM: &str = "tk-form:";
    pub const CLOSE: &str = "tk-close:";
    pub const CLOSE_YES: &str = "tk-close-yes:";
    pub const CLAIM: &str = "tk-claim:";
    pub const REOPEN: &str = "tk-reopen:";
    pub const TRANSCRIPT: &str = "tk-transcript:";
    pub const DELETE: &str = "tk-delete:";
    /// 1.0's panel button.
    pub const OLD_OPEN: &str = "open";

    pub fn open(kind: &str) -> String {
        format!("{OPEN}{kind}")
    }
    pub fn form(kind: &str) -> String {
        format!("{FORM}{kind}")
    }
    pub fn close(n: u32) -> String {
        format!("{CLOSE}{n}")
    }
    pub fn close_yes(n: u32) -> String {
        format!("{CLOSE_YES}{n}")
    }
    pub fn claim(n: u32) -> String {
        format!("{CLAIM}{n}")
    }
    pub fn reopen(n: u32) -> String {
        format!("{REOPEN}{n}")
    }
    pub fn transcript(n: u32) -> String {
        format!("{TRANSCRIPT}{n}")
    }
    pub fn delete(n: u32) -> String {
        format!("{DELETE}{n}")
    }
}

/// Runs the button a member pressed.
pub fn run(bot: &mut Tickets, ctx: &Context, component: &ComponentData) {
    let id = component.custom_id.as_str();
    if id == ids::OLD_OPEN {
        let first = bot.settings.types.first().map(|t| t.key.clone());
        open::show_form(bot, ctx, first.as_deref().unwrap_or_default());
        return;
    }
    if let Some(kind) = id.strip_prefix(ids::OPEN) {
        open::show_form(bot, ctx, kind);
        return;
    }
    let Some((prefix, n)) = id.rsplit_once(':') else {
        return;
    };
    let Ok(n) = n.parse::<u32>() else { return };
    match format!("{prefix}:").as_str() {
        ids::CLOSE => tickets::ask_close(bot, ctx, n),
        ids::CLOSE_YES => tickets::close(bot, ctx, n, None),
        ids::CLAIM => tickets::claim(bot, ctx, n),
        ids::REOPEN => tickets::reopen(bot, ctx, n),
        ids::TRANSCRIPT => tickets::file_transcript(bot, ctx, n),
        ids::DELETE => tickets::delete(bot, ctx, n),
        "claim:" | "close:" => {
            let _ = ctx.reply_ephemeral(
                "This ticket was closed when Tickets moved to private ticket channels. Open a \
                 new one from the panel if you still need help.",
            );
        }
        _ => {}
    }
}

/// Runs the form a member sent.
pub fn submit(bot: &mut Tickets, ctx: &Context, form: &ModalData) {
    if let Some(kind) = form.custom_id.strip_prefix(ids::FORM) {
        open::submit(bot, ctx, kind, form);
    }
}
