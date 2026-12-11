//! Where the bot stands in the community's hierarchy, and so whom it can act on. The host
//! refuses a bot (as anyone) a member override for, or a move of, the owner (nobody acts on
//! the owner) or a member whose top role is at or above the bot's own (permissions §4.1, H1
//! and H2: equal positions block too, and Administrator does not lift it). Knowing it first,
//! the bot skips those calls and says what it does instead.

use zaun_bot::permissions::{EVERYONE_ROLE_ID, top_position};
use zaun_bot::prelude::*;
use zaun_bot::types::Role;

/// Whether the bot can act on a member (set their override, move them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Their top role is below the bot's.
    Yes,
    /// The community owner: above everyone.
    Owner,
    /// Their top role is at or above the bot's.
    Above,
    /// The bot could not tell (it reads its roles or the member's from the host): it tries,
    /// and the host decides.
    Unknown,
}

impl Reach {
    /// Whether the bot should try to act on them.
    #[must_use]
    pub const fn acts(self) -> bool {
        matches!(self, Self::Yes | Self::Unknown)
    }
}

/// The community's owner, its roles, and the bot's top position.
#[derive(Debug, Clone, Default)]
pub struct Standing {
    /// The owner's member id, when the host said.
    pub owner: Option<Id>,
    /// Every role.
    pub roles: Vec<Role>,
    /// The bot's own roles (its managed role, and any the staff gave it).
    pub mine: Vec<Id>,
    /// The bot's top position, when known.
    pub top: Option<u32>,
}

impl Standing {
    /// Reads it from the host: the community (its owner), the roles, the bot's member record
    /// (through the SDK's member cache).
    #[must_use]
    pub fn read(ctx: &Context) -> Self {
        let community = ctx.community();
        let owner = community.info().ok().map(|i| i.owner_id);
        let roles = community.roles().fetch_all().unwrap_or_default();
        let me = ctx.me();
        let mut mine: Vec<Id> = me
            .and_then(|r| ctx.members().fetch(&r.member_id).ok())
            .map(|m| m.role_ids)
            .unwrap_or_default();
        // The bot's managed role, even when its member record could not be read.
        if let Some(bot) = me.map(|r| r.bot_id.as_str()) {
            for r in &roles {
                if r.managed_by.as_deref() == Some(bot) && !mine.contains(&r.role_id) {
                    mine.push(r.role_id.clone());
                }
            }
        }
        let top = (!roles.is_empty() && !mine.is_empty()).then(|| top_position(&mine, &roles));
        Self {
            owner,
            roles,
            mine,
            top,
        }
    }

    /// Whether the bot can act on `member_id`, who holds `role_ids`.
    #[must_use]
    pub fn reach(&self, member_id: &str, role_ids: &[Id]) -> Reach {
        if self.owner.as_deref() == Some(member_id) {
            return Reach::Owner;
        }
        match self.top {
            Some(top) if top_position(role_ids, &self.roles) >= top => Reach::Above,
            Some(_) => Reach::Yes,
            None => Reach::Unknown,
        }
    }

    /// As [`reach`](Self::reach), reading the member's roles through the member cache.
    #[must_use]
    pub fn reach_id(&self, ctx: &Context, member_id: &str) -> Reach {
        if self.owner.as_deref() == Some(member_id) {
            return Reach::Owner;
        }
        match ctx.members().fetch(member_id) {
            Ok(m) => self.reach(member_id, &m.role_ids),
            Err(_) => Reach::Unknown,
        }
    }

    /// The bot's top role (its highest).
    #[must_use]
    pub fn my_role(&self) -> Option<&Role> {
        self.roles
            .iter()
            .filter(|r| self.mine.contains(&r.role_id))
            .max_by_key(|r| r.position)
    }

    /// The roles people hold that rank at or above the bot's top role, highest first: their
    /// members are out of its reach. Other bots' roles and the bot's own are left out.
    #[must_use]
    pub fn above_me(&self) -> Vec<&Role> {
        let Some(top) = self.top else {
            return Vec::new();
        };
        let mut above: Vec<&Role> = self
            .roles
            .iter()
            .filter(|r| {
                r.position >= top
                    && r.role_id != EVERYONE_ROLE_ID
                    && r.managed_by.is_none()
                    && !self.mine.contains(&r.role_id)
            })
            .collect();
        above.sort_by_key(|r| std::cmp::Reverse(r.position));
        above
    }
}

#[cfg(test)]
pub(crate) mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    pub fn role(id: &str, position: u32, managed_by: Option<&str>) -> Role {
        Role {
            role_id: id.into(),
            name: id.to_lowercase(),
            color: None,
            position,
            permissions: 0,
            managed_by: managed_by.map(str::to_owned),
        }
    }

    fn standing(top: u32) -> Standing {
        Standing {
            owner: Some("OWNER".into()),
            roles: vec![
                role(EVERYONE_ROLE_ID, 0, None),
                role("MOD", 3, None),
                role("BOTROLE", top, Some("BOT")),
                role("ADMIN", 8, None),
                role("OTHERBOT", 9, Some("X")),
            ],
            mine: vec!["BOTROLE".into()],
            top: Some(top),
        }
    }

    /// As the host: nobody reaches the owner, and only a strictly lower top role is reached.
    #[test]
    fn reach_follows_the_hierarchy() {
        let s = standing(5);
        assert_eq!(s.reach("OWNER", &[]), Reach::Owner);
        assert_eq!(s.reach("A", &[]), Reach::Yes);
        assert_eq!(s.reach("A", &["MOD".into()]), Reach::Yes);
        assert_eq!(s.reach("A", &["ADMIN".into()]), Reach::Above);
        // The same top position blocks too.
        assert_eq!(s.reach("A", &["BOTROLE".into()]), Reach::Above);
        assert_eq!(
            s.above_me().iter().map(|r| &r.role_id).collect::<Vec<_>>(),
            ["ADMIN"]
        );
        assert_eq!(s.my_role().unwrap().role_id, "BOTROLE");
        let low = standing(2);
        assert_eq!(
            low.above_me()
                .iter()
                .map(|r| &r.role_id)
                .collect::<Vec<_>>(),
            ["ADMIN", "MOD"]
        );
        let unknown = Standing::default();
        assert_eq!(unknown.reach("A", &[]), Reach::Unknown);
        assert!(Reach::Unknown.acts() && !Reach::Above.acts() && !Reach::Owner.acts());
    }
}
