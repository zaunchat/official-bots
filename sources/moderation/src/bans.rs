//! The bans the bot remembers, newest last, so `/unban` can suggest them by name and reason,
//! and knows which bans the bot made itself (the host never lets a bot lift its own bans).

use serde::{Deserialize, Serialize};
use zaun_bot::prelude::*;

use crate::store;

/// At most this many bans are remembered; the oldest go first.
const BANS_KEPT: usize = 200;

/// A ban, kept for `/unban`'s suggestions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BanRecord {
    pub member: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub at: u64,
    /// Banned through this bot: the host never lets a bot lift its own bans.
    #[serde(default)]
    pub by_me: bool,
}

/// The remembered bans, oldest first.
pub fn list() -> Vec<BanRecord> {
    store::load(store::BANS).unwrap_or_default()
}

/// Remembers a ban, replacing an older one of the same member.
pub fn remember(record: BanRecord) {
    let mut bans = list();
    bans.retain(|b| b.member != record.member);
    bans.push(record);
    let extra = bans.len().saturating_sub(BANS_KEPT);
    bans.drain(..extra);
    if let Err(code) = store::save(store::BANS, &bans) {
        log_info!("ban list not saved: {code}");
    }
}

/// Forgets the ban of `member`, once it is lifted.
pub fn forget(member: &str) {
    let mut bans = list();
    let before = bans.len();
    bans.retain(|b| b.member != member);
    if bans.len() != before
        && let Err(code) = store::save(store::BANS, &bans)
    {
        log_info!("ban list not saved: {code}");
    }
}
