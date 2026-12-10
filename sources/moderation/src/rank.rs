//! Who may act on whom through the bot. The host checks the bot's own rank, not the rank of
//! the moderator who used the command, so the bot checks the moderator's itself, the way the
//! host would (permissions §4.1, H1 and H2): nobody acts on the owner or on themselves, and a
//! moderator acts only on members whose highest role is strictly below theirs (the SDK's
//! `permissions::outranks`). The owner is above everyone.

use zaun_bot::permissions::outranks;
use zaun_bot::types::Role;

/// Why a moderator may not act on a member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The moderator named themselves.
    Myself,
    /// The member is the owner.
    Owner,
    /// The member is the bot.
    Bot,
    /// The member's highest role is not below the moderator's.
    Rank,
}

impl Refusal {
    /// A sentence for the moderator.
    #[must_use]
    pub fn say(&self, owner_known: bool) -> String {
        match self {
            Self::Myself => "You can't do that to yourself.".to_owned(),
            Self::Owner => "Nobody can do that to the owner.".to_owned(),
            Self::Bot => "I won't do that to myself.".to_owned(),
            Self::Rank if owner_known => {
                "You can't: their highest role is not below yours.".to_owned()
            }
            Self::Rank => "You can't: their highest role is not below yours. (If you are the \
                           owner, use `/mod-settings show` once, so I know.)"
                .to_owned(),
        }
    }
}

/// Checks that `actor` (with roles `actor_roles`) may act on `target` (with roles
/// `target_roles`), among the community's `roles`. `owner` is the owner's id, when the bot
/// knows it; `me` is the bot's.
///
/// # Errors
/// Why not.
pub fn check(
    actor: (&str, &[String]),
    target: (&str, &[String]),
    owner: Option<&str>,
    me: Option<&str>,
    roles: &[Role],
) -> Result<(), Refusal> {
    let (actor_id, actor_roles) = actor;
    let (target_id, target_roles) = target;
    if actor_id == target_id {
        return Err(Refusal::Myself);
    }
    if me == Some(target_id) {
        return Err(Refusal::Bot);
    }
    if owner == Some(target_id) {
        return Err(Refusal::Owner);
    }
    if owner == Some(actor_id) {
        return Ok(());
    }
    if outranks(actor_roles, target_roles, roles) {
        Ok(())
    } else {
        Err(Refusal::Rank)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zaun_bot::permissions::top_position;

    fn roles(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| (*s).to_owned()).collect()
    }

    fn positions() -> Vec<Role> {
        [("admin", 10), ("mod", 5), ("helper", 2)]
            .into_iter()
            .map(|(id, position)| Role {
                role_id: id.to_owned(),
                name: id.to_owned(),
                color: None,
                position,
                permissions: 0,
                managed_by: None,
            })
            .collect()
    }

    #[test]
    fn moderators_act_only_below_themselves() {
        let p = positions();
        let (mod_, helper, none) = (roles(&["mod"]), roles(&["helper"]), roles(&[]));
        assert_eq!(check(("m", &mod_), ("h", &helper), None, None, &p), Ok(()));
        assert_eq!(check(("m", &mod_), ("x", &none), None, None, &p), Ok(()));
        assert_eq!(
            check(("m", &mod_), ("m2", &mod_), None, None, &p),
            Err(Refusal::Rank)
        );
        assert_eq!(
            check(("h", &helper), ("m", &mod_), None, None, &p),
            Err(Refusal::Rank)
        );
        // Two members without roles: nobody is above anybody.
        assert_eq!(
            check(("a", &none), ("b", &none), None, None, &p),
            Err(Refusal::Rank)
        );
    }

    #[test]
    fn the_owner_is_above_everyone_and_out_of_reach() {
        let p = positions();
        let (admin, none) = (roles(&["admin"]), roles(&[]));
        assert_eq!(
            check(("o", &none), ("a", &admin), Some("o"), None, &p),
            Ok(())
        );
        assert_eq!(
            check(("a", &admin), ("o", &none), Some("o"), None, &p),
            Err(Refusal::Owner)
        );
    }

    #[test]
    fn not_yourself_and_not_the_bot() {
        let p = positions();
        let admin = roles(&["admin"]);
        assert_eq!(
            check(("a", &admin), ("a", &admin), None, None, &p),
            Err(Refusal::Myself)
        );
        assert_eq!(
            check(("a", &admin), ("bot", &[]), None, Some("bot"), &p),
            Err(Refusal::Bot)
        );
    }

    #[test]
    fn unknown_roles_count_as_none() {
        let p = positions();
        assert_eq!(top_position(&roles(&["gone", "helper"]), &p), 2);
        assert_eq!(top_position(&roles(&["gone"]), &p), 0);
    }
}
