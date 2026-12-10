//! The poll's buttons. Each file handles one kind, named by what its `custom_id` starts with:
//! `v:` votes, `c:` closes. The rest of the id names the poll. `commands/mod.rs` routes them
//! by that name.

pub mod close;
pub mod vote;
