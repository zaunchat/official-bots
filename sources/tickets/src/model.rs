//! Tickets and the settings, as stored, and the rules: the ticket types a panel offers, how a
//! ticket's channel is named, who may do what, the permission overrides of an open and a
//! closed ticket, and the steps of a ticket's life (claimed, closed, reopened). No host calls
//! here, so all of it is tested natively.

use serde::{Deserialize, Serialize};
use zaun_bot::channel_admin::bits;
use zaun_bot::channel_admin::{OverrideTarget, PermissionOverride};

/// The most open tickets of one type a member may have at once.
pub const LIMIT_MAX: u8 = 5;
/// The most ticket types (buttons on a panel: Support, Report, Appeal...).
pub const TYPES_MAX: usize = 5;
/// The most members remembered as having set tickets up ([`Settings::admins`]).
pub const ADMINS_MAX: usize = 20;
/// The most members a ticket may have besides its opener.
pub const ADDED_MAX: usize = 20;
/// The longest channel name the host takes.
const CHANNEL_NAME_MAX: usize = 100;

/// What a ticket's members may do in its channel while it is open.
pub const TALK: u64 = bits::VIEW_CHANNEL
    | bits::SEND_MESSAGES
    | bits::READ_MESSAGE_HISTORY
    | bits::ATTACH_FILES
    | bits::EMBED_LINKS
    | bits::ADD_REACTIONS;
/// What they keep once it is closed: they read it, they no longer write.
pub const READ: u64 = bits::VIEW_CHANNEL | bits::READ_MESSAGE_HISTORY;
/// What a closed ticket takes from its members.
pub const SILENCED: u64 = TALK & !READ;
/// What the bot needs in a ticket's channel and its category, besides what its role gives:
/// to see them, write and post the transcript, and change the members' overrides.
pub const BOT: u64 = TALK | bits::MANAGE_CHANNELS | bits::MANAGE_ROLES;

const fn one() -> u8 {
    1
}

/// How a ticket's channel is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Naming {
    /// `ticket-0042`.
    #[default]
    Number,
    /// `ticket-alice` (the opener's name).
    Name,
}

/// One kind of ticket, one button on a panel: where its channels go and who works on them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketType {
    /// Short, from the name: `support`. In the buttons' ids.
    pub key: String,
    /// The button's text: `Support`.
    pub name: String,
    /// The category its channels are created in. Its overrides decide who else sees them:
    /// `@everyone` denied, the staff and the bot allowed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// The role that works on these tickets: mentioned when one opens, and allowed to claim,
    /// close and add members.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staff_role: Option<String>,
}

/// What the community set up, stored under `config`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// The kinds of tickets; the first is the one `/ticket open` uses by default.
    #[serde(default)]
    pub types: Vec<TicketType>,
    /// Staff for every type, besides each type's own role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staff_role: Option<String>,
    /// Where opens, closes and transcripts go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_channel: Option<String>,
    #[serde(default)]
    pub naming: Naming,
    /// Open tickets of one type per member.
    #[serde(default = "one")]
    pub limit: u8,
    /// Whether the opener also gets the transcript by direct message when a ticket is deleted.
    #[serde(default)]
    pub dm_transcript: bool,
    /// Members who used `/tickets` (the host lets only those who manage the community): staff
    /// for every type, the owner included, who may hold no role at all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub admins: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            types: Vec::new(),
            staff_role: None,
            log_channel: None,
            naming: Naming::Number,
            limit: 1,
            dm_transcript: false,
            admins: Vec::new(),
        }
    }
}

/// `Support Team!` → `support-team`: lowercase letters, digits and single hyphens.
#[must_use]
pub fn slug(text: &str, max: usize) -> String {
    let mut out = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.chars().count() >= max {
            break;
        }
    }
    out.trim_end_matches('-').to_owned()
}

impl Settings {
    /// The type `key`.
    #[must_use]
    pub fn kind(&self, key: &str) -> Option<&TicketType> {
        self.types.iter().find(|t| t.key == key)
    }

    /// Adds the type `name`, or changes the one with that name. `category` and `role`
    /// replace what it had when given.
    ///
    /// # Errors
    /// A sentence for the moderator.
    pub fn set_type(
        &mut self,
        name: &str,
        category: Option<String>,
        staff_role: Option<String>,
    ) -> Result<&TicketType, String> {
        let name = name.trim();
        let key = slug(name, 20);
        if key.is_empty() || name.chars().count() > 40 {
            return Err("a type's name has 1 to 40 characters, with a letter or a digit".into());
        }
        let at = match self.types.iter().position(|t| t.key == key) {
            Some(at) => at,
            None if self.types.len() >= TYPES_MAX => {
                return Err(format!("there are already {TYPES_MAX} types"));
            }
            None => {
                self.types.push(TicketType {
                    key,
                    name: name.to_owned(),
                    category: None,
                    staff_role: None,
                });
                self.types.len() - 1
            }
        };
        let t = &mut self.types[at];
        t.name = name.to_owned();
        if category.is_some() {
            t.category = category;
        }
        if staff_role.is_some() {
            t.staff_role = staff_role;
        }
        Ok(&self.types[at])
    }

    /// The roles that work on tickets of type `key`: its own and the shared one.
    #[must_use]
    pub fn staff_roles(&self, key: &str) -> Vec<String> {
        let own = self.kind(key).and_then(|t| t.staff_role.clone());
        own.into_iter()
            .chain(self.staff_role.clone())
            .fold(Vec::new(), |mut v, r| {
                if !v.contains(&r) {
                    v.push(r);
                }
                v
            })
    }

    /// Whether `member`, with `roles`, is staff for tickets of type `key`. `manager` when the
    /// member's roles give them `ADMINISTRATOR` or `MANAGE_CHANNELS`: they are staff anywhere,
    /// as are the members who set tickets up.
    #[must_use]
    pub fn is_staff(&self, key: &str, member: &str, roles: &[String], manager: bool) -> bool {
        manager
            || self.admins.iter().any(|a| a == member)
            || self.staff_roles(key).iter().any(|r| roles.contains(r))
    }

    /// Remembers `member` as someone who sets tickets up (the newest [`ADMINS_MAX`]).
    pub fn remember_admin(&mut self, member: &str) {
        self.admins.retain(|a| a != member);
        self.admins.push(member.to_owned());
        let extra = self.admins.len().saturating_sub(ADMINS_MAX);
        self.admins.drain(..extra);
    }

    /// The name of ticket `number`'s channel, opened by `opener`.
    #[must_use]
    pub fn channel_name(&self, number: u32, opener: &str) -> String {
        channel_name(self.naming, number, opener)
    }
}

/// `ticket-0042`, or `ticket-alice` (`ticket-0042` when the name has nothing to keep).
#[must_use]
pub fn channel_name(naming: Naming, number: u32, opener: &str) -> String {
    let by_number = format!("ticket-{number:04}");
    match naming {
        Naming::Number => by_number,
        Naming::Name => match slug(opener, CHANNEL_NAME_MAX - 7) {
            s if s.is_empty() => by_number,
            s => format!("ticket-{s}"),
        },
    }
}

/// `closed-0042` for a closed ticket's channel.
#[must_use]
pub fn closed_name(number: u32) -> String {
    format!("closed-{number:04}")
}

/// `#0042`.
#[must_use]
pub fn tag(number: u32) -> String {
    format!("#{number:04}")
}

/// Where a ticket is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Open,
    /// Its members read it but no longer write; the staff may reopen or delete it.
    Closed,
    /// Its channel is being deleted (after a short wait).
    Deleting,
}

/// A ticket, stored under `t:<number>` until its channel is deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub number: u32,
    /// Its own channel.
    pub channel: String,
    /// Its type's key.
    pub kind: String,
    pub opener: String,
    pub opener_name: String,
    pub reason: String,
    pub opened_at: u64,
    pub status: Status,
    /// Members the staff added.
    #[serde(default)]
    pub added: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claimed_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<u64>,
    /// The welcome message, with the Close and Claim buttons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub welcome: Option<String>,
}

/// Why a step can't be taken, in words for the member who tried.
pub type Refusal = String;

impl Ticket {
    /// Everyone on the member side: the opener and the members added.
    #[must_use]
    pub fn members(&self) -> Vec<String> {
        std::iter::once(self.opener.clone())
            .chain(self.added.iter().cloned())
            .collect()
    }

    /// Whether `member` is on the member side.
    #[must_use]
    pub fn has_member(&self, member: &str) -> bool {
        self.opener == member || self.added.iter().any(|m| m == member)
    }

    /// A staff member takes it on.
    ///
    /// # Errors
    /// It is not open, or someone claimed it already.
    pub fn claim(&mut self, by: &str) -> Result<(), Refusal> {
        if self.status != Status::Open {
            return Err(format!("Ticket {} is not open.", tag(self.number)));
        }
        if let Some(c) = &self.claimed_by {
            return Err(if c == by {
                "You already claimed this ticket.".into()
            } else {
                format!("<@{c}> already claimed this ticket.")
            });
        }
        self.claimed_by = Some(by.to_owned());
        Ok(())
    }

    /// Closes it.
    ///
    /// # Errors
    /// It is already closed.
    pub fn close(&mut self, by: &str, reason: Option<String>, at: u64) -> Result<(), Refusal> {
        if self.status != Status::Open {
            return Err(format!("Ticket {} is already closed.", tag(self.number)));
        }
        self.status = Status::Closed;
        self.closed_by = Some(by.to_owned());
        self.close_reason = reason;
        self.closed_at = Some(at);
        Ok(())
    }

    /// Opens it again.
    ///
    /// # Errors
    /// It is not closed.
    pub fn reopen(&mut self) -> Result<(), Refusal> {
        if self.status != Status::Closed {
            return Err(format!("Ticket {} is not closed.", tag(self.number)));
        }
        self.status = Status::Open;
        self.closed_by = None;
        self.close_reason = None;
        self.closed_at = None;
        Ok(())
    }

    /// Marks it for deletion.
    ///
    /// # Errors
    /// It is open (close it first) or already being deleted.
    pub fn delete(&mut self) -> Result<(), Refusal> {
        match self.status {
            Status::Closed => {
                self.status = Status::Deleting;
                Ok(())
            }
            Status::Open => Err("Close the ticket before deleting it.".into()),
            Status::Deleting => Err("This ticket is already being deleted.".into()),
        }
    }

    /// The overrides its members get now: all of [`TALK`] while it is open, [`READ`] only
    /// once it is closed.
    #[must_use]
    pub fn member_overrides(&self) -> Vec<PermissionOverride> {
        self.members()
            .iter()
            .map(|m| member_override(m, self.status == Status::Open))
            .collect()
    }
}

/// A ticket member's override: [`TALK`] while `open`, else [`READ`] with [`SILENCED`] denied.
#[must_use]
pub fn member_override(member: &str, open: bool) -> PermissionOverride {
    if open {
        PermissionOverride::member(member, TALK, 0)
    } else {
        PermissionOverride::member(member, READ, SILENCED)
    }
}

/// The overrides of a ticket channel made without a category: nobody sees it but the bot,
/// the staff roles and the opener.
#[must_use]
pub fn private_overrides(me: &str, staff: &[String], opener: &str) -> Vec<PermissionOverride> {
    let mut list = vec![
        PermissionOverride::role(zaun_bot::channel_admin::EVERYONE, 0, bits::VIEW_CHANNEL),
        PermissionOverride::member(me, BOT, 0),
    ];
    list.extend(staff.iter().map(|r| PermissionOverride::role(r, TALK, 0)));
    if opener != me {
        list.push(member_override(opener, true));
    }
    list
}

/// What a category's overrides may hold: the bits that apply to a category (permissions
/// §1.3). Its channels' sending bits come from the roles.
pub const CATEGORY_BOT: u64 = bits::VIEW_CHANNEL | bits::MANAGE_CHANNELS | bits::MANAGE_ROLES;

/// The overrides of a tickets category: `@everyone` kept out, the bot and the staff in. The
/// ticket channels made in it follow them.
#[must_use]
pub fn category_overrides(me: &str, staff: &[String]) -> Vec<PermissionOverride> {
    let mut list = vec![
        PermissionOverride::role(zaun_bot::channel_admin::EVERYONE, 0, bits::VIEW_CHANNEL),
        PermissionOverride::member(me, CATEGORY_BOT, 0),
    ];
    list.extend(
        staff
            .iter()
            .map(|r| PermissionOverride::role(r, bits::VIEW_CHANNEL, 0)),
    );
    list
}

/// Whether `overrides` (a category's) keep `@everyone` out.
#[must_use]
pub fn keeps_everyone_out(overrides: &[PermissionOverride]) -> bool {
    overrides.iter().any(|o| {
        matches!(&o.target, OverrideTarget::Role(r) if r == zaun_bot::channel_admin::EVERYONE)
            && o.deny & bits::VIEW_CHANNEL != 0
    })
}

/// How many tickets of type `kind` `member` has open (not deleted) in `tickets`.
pub fn open_count<'a>(
    tickets: impl Iterator<Item = &'a Ticket>,
    member: &str,
    kind: &str,
) -> usize {
    tickets
        .filter(|t| t.opener == member && t.kind == kind && t.status == Status::Open)
        .count()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// `m:<id>` or `r:<id>`: whom an override is for.
    fn who(o: &PermissionOverride) -> String {
        match &o.target {
            OverrideTarget::Member(m) => format!("m:{m}"),
            OverrideTarget::Role(r) => format!("r:{r}"),
        }
    }

    fn ticket() -> Ticket {
        Ticket {
            number: 42,
            channel: "c42".into(),
            kind: "support".into(),
            opener: "o".into(),
            opener_name: "Opener".into(),
            reason: "help".into(),
            opened_at: 0,
            status: Status::Open,
            added: vec!["a".into()],
            claimed_by: None,
            closed_by: None,
            close_reason: None,
            closed_at: None,
            welcome: None,
        }
    }

    #[test]
    fn channel_names() {
        assert_eq!(channel_name(Naming::Number, 42, "Alice"), "ticket-0042");
        assert_eq!(channel_name(Naming::Number, 12_345, "x"), "ticket-12345");
        assert_eq!(channel_name(Naming::Name, 42, "Alice B."), "ticket-alice-b");
        assert_eq!(channel_name(Naming::Name, 42, "  ✨ "), "ticket-0042");
        assert_eq!(
            channel_name(Naming::Name, 1, "Ömer Çelik"),
            "ticket-ömer-çelik"
        );
        let long = "a".repeat(300);
        assert_eq!(channel_name(Naming::Name, 1, &long).chars().count(), 100);
        assert_eq!(closed_name(42), "closed-0042");
        assert_eq!(tag(7), "#0007");
    }

    #[test]
    fn types_are_added_by_name_and_changed_in_place() {
        let mut s = Settings::default();
        s.set_type("Support", Some("cat".into()), Some("mods".into()))
            .unwrap();
        s.set_type("Ban appeal", None, None).unwrap();
        assert_eq!(s.types[1].key, "ban-appeal");
        // Same name again: changed, not added; what isn't given is kept.
        s.set_type("support", None, Some("helpers".into())).unwrap();
        assert_eq!(s.types.len(), 2);
        assert_eq!(s.types[0].category.as_deref(), Some("cat"));
        assert_eq!(s.types[0].staff_role.as_deref(), Some("helpers"));
        assert!(s.set_type("!!!", None, None).is_err());
        for n in 0..3 {
            s.set_type(&format!("t{n}"), None, None).unwrap();
        }
        assert!(s.set_type("one too many", None, None).is_err());
    }

    #[test]
    fn staff_are_the_types_role_the_shared_one_or_managers() {
        let mut s = Settings::default();
        s.set_type("Support", None, Some("mods".into())).unwrap();
        s.staff_role = Some("admins".into());
        assert_eq!(s.staff_roles("support"), ["mods", "admins"]);
        assert!(s.is_staff("support", "m", &["mods".into()], false));
        assert!(s.is_staff("support", "m", &["admins".into()], false));
        assert!(!s.is_staff("support", "m", &["members".into()], false));
        assert!(s.is_staff("support", "m", &[], true));
        // Whoever set tickets up (the owner too, with no role) is staff.
        assert!(!s.is_staff("support", "owner", &[], false));
        s.remember_admin("owner");
        s.remember_admin("owner");
        assert_eq!(s.admins, ["owner"]);
        assert!(s.is_staff("support", "owner", &[], false));
        for i in 0..ADMINS_MAX {
            s.remember_admin(&format!("a{i}"));
        }
        assert_eq!(s.admins.len(), ADMINS_MAX);
        assert!(!s.admins.contains(&"owner".to_owned()));
        s.staff_role = Some("mods".into());
        assert_eq!(s.staff_roles("support"), ["mods"]);
    }

    #[test]
    fn overrides_of_an_open_and_a_closed_ticket() {
        let mut t = ticket();
        let open = t.member_overrides();
        assert_eq!(open.len(), 2);
        assert_eq!(who(&open[0]), "m:o");
        assert_eq!((open[0].allow, open[0].deny), (TALK, 0));
        t.close("s", None, 5).unwrap();
        let closed = t.member_overrides();
        assert_eq!((closed[1].allow, closed[1].deny), (READ, SILENCED));
        assert_eq!(READ & SILENCED, 0);
        assert_eq!(SILENCED & bits::SEND_MESSAGES, bits::SEND_MESSAGES);
        assert_eq!(SILENCED & bits::VIEW_CHANNEL, 0);
    }

    #[test]
    fn a_private_channel_keeps_everyone_out() {
        let list = private_overrides("bot", &["mods".into()], "o");
        assert!(keeps_everyone_out(&list));
        assert_eq!(list.len(), 4);
        assert_eq!(who(&list[1]), "m:bot");
        assert_eq!(list[1].allow & BOT, BOT);
        assert_eq!(who(&list[2]), "r:mods");
        assert_eq!(who(&list[3]), "m:o");
        assert_eq!(list[3].allow, TALK);
        let cat = category_overrides("bot", &["mods".into()]);
        assert!(keeps_everyone_out(&cat));
        assert_eq!((who(&cat[1]), cat[1].allow), ("m:bot".into(), CATEGORY_BOT));
        assert_eq!(
            (who(&cat[2]), cat[2].allow),
            ("r:mods".into(), bits::VIEW_CHANNEL)
        );
        assert!(cat.iter().all(|o| (o.allow | o.deny) & !CATEGORY_BOT == 0));
        assert!(!keeps_everyone_out(&[PermissionOverride::role(
            zaun_bot::channel_admin::EVERYONE,
            0,
            bits::SEND_MESSAGES
        )]));
    }

    #[test]
    fn a_ticket_is_claimed_closed_reopened_and_deleted_in_order() {
        let mut t = ticket();
        assert!(t.delete().is_err());
        assert!(t.reopen().is_err());
        t.claim("s").unwrap();
        assert!(t.claim("s").unwrap_err().contains("already claimed"));
        assert!(t.claim("x").unwrap_err().contains("<@s>"));
        t.close("s", Some("done".into()), 9).unwrap();
        assert!(t.close("s", None, 9).is_err());
        assert!(t.claim("x").is_err());
        assert_eq!(t.closed_at, Some(9));
        t.reopen().unwrap();
        assert_eq!((t.status, t.closed_by.clone()), (Status::Open, None));
        t.close("o", None, 10).unwrap();
        t.delete().unwrap();
        assert_eq!(t.status, Status::Deleting);
        assert!(t.delete().is_err());
        assert!(t.reopen().is_err());
    }

    #[test]
    fn one_open_ticket_per_member_and_type() {
        let mut other = ticket();
        other.kind = "report".into();
        let mut closed = ticket();
        closed.status = Status::Closed;
        let all = [ticket(), other, closed];
        assert_eq!(open_count(all.iter(), "o", "support"), 1);
        assert_eq!(open_count(all.iter(), "o", "report"), 1);
        assert_eq!(open_count(all.iter(), "a", "support"), 0);
    }

    #[test]
    fn settings_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
        assert_eq!(s.limit, 1);
        assert_eq!(slug("Support Team!", 20), "support-team");
        assert_eq!(slug("a  b", 20), "a-b");
    }
}
