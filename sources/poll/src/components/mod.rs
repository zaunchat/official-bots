//! The poll's buttons. Each file handles one kind, named by what its `custom_id` starts with:
//! `v:` votes, `c:` closes. The rest of the id names the poll.

pub mod close;
pub mod vote;

use zaun_bot::prelude::*;

/// Runs the button a member clicked.
pub fn run(ctx: &Context, component: &ComponentData) {
    let id = component.custom_id.as_str();
    if let Some(rest) = id.strip_prefix(close::PREFIX) {
        close::run(ctx, rest);
    } else if let Some(rest) = id.strip_prefix(vote::PREFIX) {
        vote::run(ctx, rest);
    }
}
