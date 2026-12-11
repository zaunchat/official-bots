//! An edit entry in the mod log quotes the message's text before and after. When the message
//! is deleted, the bot takes that text back out of the entry, so the log keeps no more of a
//! message than the channel does.
//!
//! For each quoted message the bot stores where its entries are; past [`EDITS_KEPT`] messages,
//! the oldest entries lose their text at once.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
// Editing a message known only by id has no object call: the raw one.
use zaun_bot::prelude::*;
use zaun_bot::raw::messages;

use crate::modlog::{BLUE, entry};
use crate::store;

/// Logged edits whose text the bot can still take back when the message is deleted. Past
/// this, the oldest entries lose their text at once.
const EDITS_KEPT: usize = 2000;

/// A mod-log entry that quotes an edited message: what to take back if it is deleted.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditEntry {
    pub log_channel: String,
    pub log_message: String,
    pub author: String,
    pub channel: String,
}

/// The edit entry with its text taken back, once the message is deleted.
fn redacted(e: &EditEntry) -> CreateMessage {
    CreateMessage::new().embed(entry(
        "Message edited",
        BLUE,
        &[
            ("Member", mention::member(&e.author)),
            ("Channel", mention::channel(&e.channel)),
            ("Text", "*(removed: the message was deleted)*".to_owned()),
        ],
    ))
}

/// Takes the text out of the edit entries that quote `message`, now that it is gone.
pub fn take_back(message: &str) {
    let key = store::edit(message);
    let Some(entries) = store::load::<Vec<EditEntry>>(&key) else {
        return;
    };
    for e in &entries {
        if let Err(err) = messages::edit(&e.log_channel, &e.log_message, &redacted(e).build()) {
            log_info!("edit entry not taken back: {}", err.code);
        }
    }
    let _ = store::delete(&key);
}

/// Remembers an edit entry, so its text can be taken back; past [`EDITS_KEPT`], the
/// oldest entries lose their text now.
pub fn keep(message: &str, entry: EditEntry) {
    let key = store::edit(message);
    let mut entries: Vec<EditEntry> = store::load(&key).unwrap_or_default();
    entries.push(entry);
    if let Err(code) = store::save(&key, &entries) {
        log_info!("edit entry not kept: {code}");
        return;
    }
    let mut ring: VecDeque<String> = store::load(store::EDIT_RING).unwrap_or_default();
    ring.retain(|m| m != message);
    ring.push_back(message.to_owned());
    while ring.len() > EDITS_KEPT {
        if let Some(old) = ring.pop_front() {
            take_back(&old);
        }
    }
    if let Err(code) = store::save(store::EDIT_RING, &ring) {
        log_info!("edit list not saved: {code}");
    }
}
