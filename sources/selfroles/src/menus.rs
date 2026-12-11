//! The host calls around a menu: posting its message, editing it after a change, deleting it,
//! reading the community's roles, and asking who owns the community.

use zaun_bot::prelude::*;
use zaun_bot::{ChannelHandle, Log};

use crate::model::Menu;
use crate::store::Db;
use crate::{render, safety};

/// What became of a menu's message after an edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refresh {
    /// Edited.
    Edited,
    /// The menu was never posted, or its message is gone: `/roles menu repost` puts it back.
    Unposted,
    /// The edit failed for another reason (its host error code).
    Failed(String),
}

/// A handle on a message the bot knows only by its channel and id, so the message object's
/// own `edit` can change it.
fn message(channel: &str, id: &str) -> Message {
    Message {
        message_id: id.to_owned(),
        channel_id: channel.to_owned(),
        sequence: 0,
        author_id: String::new(),
        created_at: 0,
        edited_at: None,
        content: String::new(),
        embeds: Vec::new(),
        components: Vec::new(),
        flags: 0,
        reply_to: None,
        mentions: zaun_bot::mention::none(),
        attachments: Vec::new(),
        interaction: None,
    }
}

/// Posts `menu` in its channel and keeps the message's id.
///
/// # Errors
/// The host's refusal of the post.
pub fn post(db: &Db, menu: &mut Menu) -> Result<(), HostError> {
    let id = ChannelHandle::new(menu.channel.as_str()).send(render::menu(menu))?;
    menu.message = Some(id);
    db.save(menu)
}

/// Shows `menu` as it now is on its message, and saves it (marked unposted when its message is
/// gone).
pub fn refresh(db: &Db, menu: &mut Menu) -> Refresh {
    let outcome = match menu.message.as_deref() {
        None => Refresh::Unposted,
        Some(id) => match message(&menu.channel, id).edit(render::menu(menu)) {
            Ok(()) => Refresh::Edited,
            Err(e) if e.code == "NOT_FOUND" => {
                menu.message = None;
                Refresh::Unposted
            }
            Err(e) => Refresh::Failed(e.code),
        },
    };
    if let Err(e) = db.save(menu) {
        Log.info(format!("menu #{} not saved: {}", menu.id, e.code));
    }
    outcome
}

/// A sentence for the end of an answer, about how the message fared.
#[must_use]
pub fn after(refresh: &Refresh) -> &'static str {
    match refresh {
        Refresh::Edited => "",
        Refresh::Unposted => {
            " Its message is gone, so nobody sees the change yet: put it back with \
             `/roles menu repost`."
        }
        Refresh::Failed(_) => {
            " I couldn't update its message just now; it will show the change after the next \
             edit, or use `/roles menu repost`."
        }
    }
}

/// Deletes the menu's message, if it has one.
pub fn unpost(menu: &Menu) {
    if let Some(id) = &menu.message
        && let Err(e) = ChannelHandle::new(menu.channel.as_str())
            .messages()
            .delete(id)
        && e.code != "NOT_FOUND"
    {
        Log.info(format!("menu #{} message not deleted: {}", menu.id, e.code));
    }
}

/// The community's roles now.
///
/// # Errors
/// The host's refusal.
pub fn roles() -> Result<Vec<Role>, HostError> {
    Community::new().roles().fetch_all()
}

/// Whether member `member_id` owns the community.
///
/// # Errors
/// The host's refusal of the read.
pub fn is_owner(member_id: &str) -> Result<bool, HostError> {
    Ok(Community::new().info()?.owner_id == member_id)
}

/// Checks that `role` may be handed out, among `roles`, by bot `bot_id`.
///
/// # Errors
/// Why not, in plain words.
pub fn may_hand_out(db: &Db, roles: &[Role], role: &Role, bot_id: &str) -> Result<(), String> {
    safety::check(role, safety::bot_top(roles, bot_id), &db.allowed())
        .map_err(|u| u.say(&role.name))
}
