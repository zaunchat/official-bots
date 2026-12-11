//! What the staff set up: the Verified role, the panel's channel, the challenge, the limits,
//! the kick, the staff log and the raid rule; and which roles may be the Verified role. No
//! host calls; tested natively.

use serde::{Deserialize, Serialize};
use zaun_bot::Permissions as P;
use zaun_bot::permissions::EVERYONE_ROLE_ID;
use zaun_bot::types::{Id, Role};

use crate::challenge::Kind;
use crate::raid::RaidRule;

/// The settings, kept in storage under `settings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The role verified members get.
    pub role: Option<Id>,
    /// The channel of the panel (and of the picture challenges).
    pub channel: Option<Id>,
    /// The panel message there.
    pub panel: Option<Id>,
    /// What **Verify** asks for.
    pub challenge: Kind,
    /// The staff's question, and the answers accepted.
    pub question: Option<String>,
    pub answers: Vec<String>,
    /// Tries before a cooldown.
    pub attempts: u32,
    /// The cooldown, minutes.
    pub cooldown_min: u32,
    /// How long a challenge may be answered, minutes.
    pub expires_min: u32,
    /// Kick members still unverified this many minutes after joining; none: never.
    pub kick_after_min: Option<u32>,
    /// The staff log channel.
    pub log: Option<Id>,
    /// The raid rule; none: raid detection off.
    pub raid: Option<RaidRule>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            role: None,
            channel: None,
            panel: None,
            challenge: Kind::Button,
            question: None,
            answers: Vec::new(),
            attempts: 3,
            cooldown_min: 10,
            expires_min: 5,
            kick_after_min: None,
            log: None,
            raid: Some(RaidRule::default()),
        }
    }
}

impl Settings {
    /// Whether verification is set up (a role and a panel channel).
    #[must_use]
    pub const fn ready(&self) -> bool {
        self.role.is_some() && self.channel.is_some()
    }

    /// Whether a question with answers is set.
    #[must_use]
    pub fn has_question(&self) -> bool {
        self.question.is_some() && !self.answers.is_empty()
    }

    /// The cooldown, ms.
    #[must_use]
    pub fn cooldown_ms(&self) -> u64 {
        u64::from(self.cooldown_min.max(1)) * 60_000
    }

    /// How long a challenge lasts, ms.
    #[must_use]
    pub fn expires_ms(&self) -> u64 {
        u64::from(self.expires_min.max(1)) * 60_000
    }
}

/// Bits a role that anyone can get by passing a challenge must never carry: running the
/// community, moderating, or reaching everyone at once.
pub const DANGEROUS: P = P::ADMINISTRATOR
    .union(P::MANAGE_CHANNELS)
    .union(P::MANAGE_ROLES)
    .union(P::MANAGE_COMMUNITY)
    .union(P::VIEW_AUDIT_LOG)
    .union(P::MANAGE_INVITES)
    .union(P::KICK_MEMBERS)
    .union(P::BAN_MEMBERS)
    .union(P::TIMEOUT_MEMBERS)
    .union(P::MANAGE_WEBHOOKS)
    .union(P::MANAGE_EMOJIS)
    .union(P::MANAGE_NICKNAMES)
    .union(P::APPROVE_MEMBERS)
    .union(P::MANAGE_MESSAGES)
    .union(P::MENTION_EVERYONE)
    .union(P::MANAGE_THREADS)
    .union(P::KEEP_FILES)
    .union(P::MANAGE_BOTS)
    .union(P::MUTE_MEMBERS)
    .union(P::DEAFEN_MEMBERS)
    .union(P::MOVE_MEMBERS)
    .union(P::MANAGE_REPORTS)
    .union(P::MANAGE_SAFETY);

/// Why `role` can't be the Verified role, with the bot's top role at `bot_top`.
///
/// # Errors
/// A sentence for the staff.
pub fn check_role(role: &Role, bot_top: u32) -> Result<(), String> {
    if role.role_id == EVERYONE_ROLE_ID {
        return Err("@everyone can't be the Verified role: everyone has it.".to_owned());
    }
    if role.managed_by.is_some() {
        return Err(format!(
            "{} belongs to a bot; pick a role of your own.",
            role.name
        ));
    }
    if role.position >= bot_top {
        return Err(format!(
            "{} is at or above my highest role, so I can't give it. Move my role above it, \
             or pick another.",
            role.name
        ));
    }
    let danger = P::from_bits(role.permissions).intersection(DANGEROUS);
    if !danger.is_empty() {
        return Err(format!(
            "{} carries powers nobody should get just by passing a check ({}). Pick a role \
             without them.",
            role.name,
            danger.describe()
        ));
    }
    Ok(())
}

/// The highest position among the bot's roles: its member's roles when known, else the roles
/// the host made for it (`managed_by`), else 0.
#[must_use]
pub fn bot_top(own_roles: Option<&[Id]>, bot_id: &str, roles: &[Role]) -> u32 {
    let managed = roles
        .iter()
        .filter(|r| r.managed_by.as_deref() == Some(bot_id))
        .map(|r| r.position)
        .max()
        .unwrap_or(0);
    let held = own_roles.map_or(0, |ids| zaun_bot::permissions::top_position(ids, roles));
    held.max(managed)
}

#[cfg(test)]
pub(crate) mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    pub fn role(id: &str, position: u32, permissions: P) -> Role {
        Role {
            role_id: id.to_owned(),
            name: format!("R{id}"),
            color: None,
            position,
            permissions: permissions.bits(),
            managed_by: None,
        }
    }

    #[test]
    fn the_verified_role_must_be_plain_and_below_the_bot() {
        assert!(check_role(&role("V", 1, P::NONE), 5).is_ok());
        assert!(check_role(&role("V", 1, P::VIEW_CHANNEL | P::SEND_MESSAGES), 5).is_ok());
        let everyone = role(EVERYONE_ROLE_ID, 0, P::NONE);
        assert!(check_role(&everyone, 5).unwrap_err().contains("everyone"));
        assert!(
            check_role(&role("V", 5, P::NONE), 5)
                .unwrap_err()
                .contains("above")
        );
        assert!(check_role(&role("V", 9, P::NONE), 5).is_err());
        let admin = check_role(&role("V", 1, P::ADMINISTRATOR), 5).unwrap_err();
        assert!(admin.contains("powers"), "{admin}");
        for bit in [
            P::BAN_MEMBERS,
            P::MANAGE_ROLES,
            P::MENTION_EVERYONE,
            P::MANAGE_SAFETY,
        ] {
            assert!(check_role(&role("V", 1, bit), 5).is_err());
        }
        let mut managed = role("V", 1, P::NONE);
        managed.managed_by = Some("B".to_owned());
        assert!(check_role(&managed, 5).unwrap_err().contains("bot"));
    }

    #[test]
    fn the_bot_top_comes_from_its_roles_or_its_managed_role() {
        let mut mine = role("BOTROLE", 4, P::NONE);
        mine.managed_by = Some("BOT".to_owned());
        let roles = vec![mine, role("HIGH", 9, P::NONE), role("LOW", 2, P::NONE)];
        assert_eq!(bot_top(None, "BOT", &roles), 4);
        assert_eq!(bot_top(Some(&["HIGH".to_owned()]), "BOT", &roles), 9);
        assert_eq!(bot_top(Some(&[]), "OTHER", &roles), 0);
    }

    #[test]
    fn defaults_are_gentle() {
        let s = Settings::default();
        assert!(!s.ready());
        assert_eq!((s.attempts, s.cooldown_min, s.expires_min), (3, 10, 5));
        assert_eq!(s.kick_after_min, None);
        assert_eq!(s.raid, Some(RaidRule::default()));
        assert_eq!(s.cooldown_ms(), 600_000);
        // Old or partial records read with the defaults.
        let s: Settings = serde_json::from_str(r#"{"role":"V"}"#).unwrap_or_default();
        assert_eq!(s.role.as_deref(), Some("V"));
        assert_eq!(s.attempts, 3);
    }
}
