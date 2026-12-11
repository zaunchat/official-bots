//! Which roles a menu may hand out, with no host calls. Never `@everyone`, never a bot's own
//! role, never a role at or above the bot's, and never a role carrying a permission that lets
//! its holder manage the community or other members, unless the community owner allowed that
//! role by name (`/roles allow-dangerous`).

use zaun_bot::Permissions as P;
use zaun_bot::permissions::EVERYONE_ROLE_ID;
use zaun_bot::types::Role;

/// Permissions that make a role dangerous to hand out to whoever presses a button: managing
/// the community, its channels, roles, members, messages, bots or safety, reading the audit
/// log, pinging everyone, pinning anyone's messages and keeping files on the host.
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
    .union(P::PIN_MESSAGES)
    .union(P::MANAGE_BOTS)
    .union(P::MUTE_MEMBERS)
    .union(P::DEAFEN_MEMBERS)
    .union(P::MOVE_MEMBERS)
    .union(P::MANAGE_REPORTS)
    .union(P::MANAGE_SAFETY);

/// Why a role may not be on a menu or handed out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unsafe {
    /// `@everyone`: every member has it already.
    Everyone,
    /// A bot's own role.
    Managed,
    /// The bot has no role of its own to measure against.
    NoOwnRole,
    /// At or above the bot's highest role.
    NotBelowMe,
    /// It carries these dangerous permissions (their plain names).
    Dangerous(String),
}

impl Unsafe {
    /// In plain words, about role `name`.
    #[must_use]
    pub fn say(&self, name: &str) -> String {
        match self {
            Self::Everyone => "everyone has @everyone already".to_owned(),
            Self::Managed => format!("**{name}** belongs to a bot"),
            Self::NoOwnRole => "I can't find my own role, so I can't tell which roles are \
                                below mine"
                .to_owned(),
            Self::NotBelowMe => format!(
                "**{name}** is not below my own role. Move my role above it in the role list \
                 first"
            ),
            Self::Dangerous(what) => format!(
                "**{name}** can {what}. Only the community owner can allow handing it out, \
                 with `/roles allow-dangerous`"
            ),
        }
    }
}

/// The bot's highest role position, from `roles`: the highest role whose `managed_by` is
/// `bot_id`.
///
/// This is a lower bound of the bot's real place: it has no `members` capability, so it cannot
/// read its own member record, and roles the owner gave it besides its own are not counted. A
/// role between the two is refused here although the host would allow it; the safe way round.
#[must_use]
pub fn bot_top(roles: &[Role], bot_id: &str) -> Option<u32> {
    roles
        .iter()
        .filter(|r| r.managed_by.as_deref() == Some(bot_id))
        .map(|r| r.position)
        .max()
}

/// Whether `role` may be handed out by a menu. `allowed` holds the roles the owner allowed
/// despite dangerous permissions.
///
/// # Errors
/// Why not.
pub fn check(role: &Role, bot_top: Option<u32>, allowed: &[String]) -> Result<(), Unsafe> {
    if role.role_id == EVERYONE_ROLE_ID {
        return Err(Unsafe::Everyone);
    }
    if role.managed_by.is_some() {
        return Err(Unsafe::Managed);
    }
    let top = bot_top.ok_or(Unsafe::NoOwnRole)?;
    if role.position >= top {
        return Err(Unsafe::NotBelowMe);
    }
    let bad = P::from_bits(role.permissions).intersection(DANGEROUS);
    if !bad.is_empty() && !allowed.contains(&role.role_id) {
        return Err(Unsafe::Dangerous(bad.describe()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: &str, position: u32, perms: P, managed: Option<&str>) -> Role {
        Role {
            role_id: id.to_owned(),
            name: id.to_owned(),
            color: None,
            position,
            permissions: perms.bits(),
            managed_by: managed.map(str::to_owned),
        }
    }

    #[test]
    fn the_bots_place_is_its_own_role() {
        let roles = [
            role("A", 9, P::NONE, None),
            role("ME", 5, P::NONE, Some("BOT")),
            role("OTHER", 7, P::NONE, Some("BOT2")),
        ];
        assert_eq!(bot_top(&roles, "BOT"), Some(5));
        assert_eq!(bot_top(&roles, "NOBODY"), None);
    }

    #[test]
    fn plain_roles_below_the_bot_pass() {
        let r = role("BLUE", 2, P::SEND_MESSAGES | P::CONNECT, None);
        assert_eq!(check(&r, Some(5), &[]), Ok(()));
    }

    #[test]
    fn refusals() {
        let everyone = role(EVERYONE_ROLE_ID, 0, P::NONE, None);
        assert_eq!(check(&everyone, Some(5), &[]), Err(Unsafe::Everyone));
        let bot = role("B", 1, P::NONE, Some("X"));
        assert_eq!(check(&bot, Some(5), &[]), Err(Unsafe::Managed));
        let same = role("S", 5, P::NONE, None);
        assert_eq!(check(&same, Some(5), &[]), Err(Unsafe::NotBelowMe));
        let above = role("H", 8, P::NONE, None);
        assert_eq!(check(&above, Some(5), &[]), Err(Unsafe::NotBelowMe));
        assert_eq!(check(&above, None, &[]), Err(Unsafe::NoOwnRole));
    }

    #[test]
    fn dangerous_bits_need_the_owner() {
        for bit in [
            P::ADMINISTRATOR,
            P::MANAGE_ROLES,
            P::BAN_MEMBERS,
            P::MANAGE_MESSAGES,
            P::MENTION_EVERYONE,
            P::MANAGE_SAFETY,
            P::MOVE_MEMBERS,
        ] {
            let r = role("D", 1, bit, None);
            assert!(matches!(check(&r, Some(5), &[]), Err(Unsafe::Dangerous(_))));
            assert_eq!(check(&r, Some(5), &["D".to_owned()]), Ok(()));
        }
        // Even an allowed role must sit below the bot.
        let r = role("D", 6, P::ADMINISTRATOR, None);
        assert_eq!(
            check(&r, Some(5), &["D".to_owned()]),
            Err(Unsafe::NotBelowMe)
        );
    }

    #[test]
    fn reasons_read_well() {
        let why = Unsafe::Dangerous(P::BAN_MEMBERS.describe()).say("Mods");
        assert!(why.contains("**Mods** can"), "{why}");
        assert!(why.contains("/roles allow-dangerous"));
        assert!(Unsafe::NotBelowMe.say("X").contains("Move my role"));
    }
}
