//! A role menu and its rules, with no host calls: what a menu holds, and what a press or a
//! pick changes for the member who made it (which roles to give, which to take away, or why
//! nothing may change).

use serde::{Deserialize, Serialize};

/// Most roles on one menu (a message holds five rows of five buttons).
pub const MAX_ROLES: usize = 25;
/// Most roles on a menu that shows both buttons and a select (four rows of buttons, and the
/// select's row).
pub const MAX_ROLES_BOTH: usize = 20;
/// Most menus a community keeps.
pub const MAX_MENUS: usize = 50;
/// The longest title.
pub const MAX_TITLE: usize = 100;
/// The longest description.
pub const MAX_DESCRIPTION: usize = 1000;

/// How members pick on a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Any number of the menu's roles (up to the menu's maximum); a press toggles one.
    #[default]
    Multiple,
    /// One role of the menu at a time: picking one takes the others away.
    Single,
    /// Roles are only given: pressing a role you hold keeps it.
    AddOnly,
    /// Roles are only taken away: pressing a role you lack does nothing.
    RemoveOnly,
}

impl Mode {
    /// From the command's choice value.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "multiple" => Self::Multiple,
            "single" => Self::Single,
            "add-only" => Self::AddOnly,
            "remove-only" => Self::RemoveOnly,
            _ => return None,
        })
    }

    /// What the menu says about it.
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Multiple => "Pick as many as you like; press again to take one off.",
            Self::Single => "Pick one: choosing another swaps it.",
            Self::AddOnly => "Pick to get a role. Roles you get here stay.",
            Self::RemoveOnly => "Pick a role you have to give it up.",
        }
    }

    /// Its name in lists.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Multiple => "multiple",
            Self::Single => "single",
            Self::AddOnly => "add-only",
            Self::RemoveOnly => "remove-only",
        }
    }
}

/// What the menu message shows to pick with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Style {
    /// One button per role.
    #[default]
    Buttons,
    /// One select menu with every role.
    Select,
    /// Both.
    Both,
}

impl Style {
    /// From the command's choice value.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "buttons" => Self::Buttons,
            "select" => Self::Select,
            "both" => Self::Both,
            _ => return None,
        })
    }

    /// How many roles a menu of this style holds.
    #[must_use]
    pub const fn capacity(self) -> usize {
        match self {
            Self::Both => MAX_ROLES_BOTH,
            Self::Buttons | Self::Select => MAX_ROLES,
        }
    }

    /// Its name in lists.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Buttons => "buttons",
            Self::Select => "select",
            Self::Both => "buttons and select",
        }
    }
}

/// One role on a menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub role_id: String,
    /// The role's name when last seen (kept up to date from role events).
    pub name: String,
    /// The label the menu shows instead of the name, if one was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl Entry {
    /// What the menu shows for it.
    #[must_use]
    pub fn shown(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }
}

/// A role menu, as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Menu {
    pub id: u32,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub style: Style,
    /// A role a member must hold to use the menu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_role: Option<String>,
    /// The most of this menu's roles one member may hold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<u8>,
    /// Where the menu is posted.
    pub channel: String,
    /// Its message; `None` when it is not posted (deleted by someone, or never sent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default)]
    pub roles: Vec<Entry>,
}

impl Menu {
    /// The entry for `role_id`.
    #[must_use]
    pub fn entry(&self, role_id: &str) -> Option<&Entry> {
        self.roles.iter().find(|e| e.role_id == role_id)
    }

    /// Whether `role_id` is on the menu.
    #[must_use]
    pub fn has(&self, role_id: &str) -> bool {
        self.entry(role_id).is_some()
    }

    /// The name shown for `role_id`, or the id when it is not on the menu.
    #[must_use]
    pub fn shown(&self, role_id: &str) -> String {
        self.entry(role_id)
            .map_or_else(|| role_id.to_owned(), |e| e.shown().to_owned())
    }

    /// The menu's roles among `held`.
    #[must_use]
    pub fn held<'a>(&self, held: &'a [String]) -> Vec<&'a String> {
        held.iter().filter(|r| self.has(r)).collect()
    }

    /// Removes `role_id` from the menu (and as the required role). Whether it changed.
    pub fn forget_role(&mut self, role_id: &str) -> bool {
        let before = self.roles.len();
        self.roles.retain(|e| e.role_id != role_id);
        let mut changed = before != self.roles.len();
        if self.required_role.as_deref() == Some(role_id) {
            self.required_role = None;
            changed = true;
        }
        changed
    }

    /// How many of its roles one member may pick in its select.
    #[must_use]
    pub fn select_max(&self) -> u8 {
        let n = u8::try_from(self.roles.len()).unwrap_or(u8::MAX);
        match self.mode {
            Mode::Single => 1.min(n),
            Mode::Multiple => self.max.map_or(n, |m| m.min(n)),
            Mode::AddOnly | Mode::RemoveOnly => n,
        }
    }
}

/// What a member did on a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Pressed one role's button.
    Press(String),
    /// Picked these roles in the select (an empty pick is allowed).
    Pick(Vec<String>),
}

/// The roles to give and to take away.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Change {
    pub add: Vec<String>,
    pub remove: Vec<String>,
}

impl Change {
    /// Whether nothing changes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.add.is_empty() && self.remove.is_empty()
    }
}

/// Why a press or pick changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The member lacks the menu's required role.
    NeedsRole(String),
    /// The change would leave them more of the menu's roles than its maximum.
    TooMany(u8),
    /// A role picked is not (or no longer) on the menu.
    NotOnMenu(String),
}

/// What `action` changes for a member holding `held`, under `menu`'s rules.
///
/// # Errors
/// Why it may not happen.
pub fn plan(menu: &Menu, held: &[String], action: &Action) -> Result<Change, Refusal> {
    if let Some(required) = &menu.required_role
        && !held.contains(required)
    {
        return Err(Refusal::NeedsRole(required.clone()));
    }
    let mine: Vec<&String> = menu.held(held);
    let holds = |r: &str| mine.iter().any(|m| m.as_str() == r);
    let mut change = Change::default();
    match action {
        Action::Press(role) => {
            if !menu.has(role) {
                return Err(Refusal::NotOnMenu(role.clone()));
            }
            let has = holds(role);
            match menu.mode {
                Mode::Multiple if has => change.remove.push(role.clone()),
                Mode::Multiple | Mode::AddOnly if !has => change.add.push(role.clone()),
                Mode::Single if has => change.remove.push(role.clone()),
                Mode::Single => {
                    change.add.push(role.clone());
                    change.remove = mine.iter().map(|r| (*r).clone()).collect();
                }
                Mode::RemoveOnly if has => change.remove.push(role.clone()),
                _ => {}
            }
        }
        Action::Pick(picked) => {
            if let Some(stray) = picked.iter().find(|r| !menu.has(r)) {
                return Err(Refusal::NotOnMenu(stray.clone()));
            }
            let picked: Vec<&String> = {
                let mut seen: Vec<&String> = Vec::new();
                for p in picked {
                    if !seen.contains(&p) {
                        seen.push(p);
                    }
                }
                seen
            };
            let unpicked = || {
                mine.iter()
                    .filter(|r| !picked.contains(r))
                    .map(|r| (*r).clone())
            };
            let new = || picked.iter().filter(|r| !holds(r)).map(|r| (*r).clone());
            match menu.mode {
                Mode::Multiple => {
                    change.add = new().collect();
                    change.remove = unpicked().collect();
                }
                Mode::Single => {
                    // A select allows one pick; more than one keeps the first.
                    if let Some(first) = picked.first() {
                        if !holds(first) {
                            change.add.push((*first).clone());
                        }
                        change.remove = mine
                            .iter()
                            .filter(|r| **r != *first)
                            .map(|r| (*r).clone())
                            .collect();
                    } else {
                        change.remove = mine.iter().map(|r| (*r).clone()).collect();
                    }
                }
                Mode::AddOnly => change.add = new().collect(),
                Mode::RemoveOnly => {
                    change.remove = picked
                        .iter()
                        .filter(|r| holds(r))
                        .map(|r| (*r).clone())
                        .collect();
                }
            }
        }
    }
    if let Some(max) = menu.max
        && !change.add.is_empty()
    {
        let after = mine.len() + change.add.len() - change.remove.len().min(mine.len());
        if after > usize::from(max) {
            return Err(Refusal::TooMany(max));
        }
    }
    Ok(change)
}

/// Checks a title, trimmed.
///
/// # Errors
/// Why it is refused.
pub fn title(text: &str) -> Result<String, String> {
    let t = text.trim();
    if t.is_empty() {
        return Err("a menu needs a title".to_owned());
    }
    if t.chars().count() > MAX_TITLE {
        return Err(format!("a title has at most {MAX_TITLE} characters"));
    }
    Ok(t.to_owned())
}

/// Checks an emoji: one short piece of text without spaces (a Unicode emoji, or a custom
/// emoji's text).
///
/// # Errors
/// Why it is refused.
pub fn emoji(text: &str) -> Result<String, String> {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > 32 || t.chars().any(char::is_whitespace) {
        return Err("an emoji is one emoji, without spaces".to_owned());
    }
    Ok(t.to_owned())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn entry(id: &str) -> Entry {
        Entry {
            role_id: id.to_owned(),
            name: id.to_lowercase(),
            label: None,
            emoji: None,
            description: None,
        }
    }

    fn menu(mode: Mode) -> Menu {
        Menu {
            id: 1,
            title: "Colors".to_owned(),
            description: None,
            mode,
            style: Style::Buttons,
            required_role: None,
            max: None,
            channel: "C".to_owned(),
            message: Some("M".to_owned()),
            roles: vec![entry("R"), entry("G"), entry("B")],
        }
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_owned()).collect()
    }

    fn change(add: &[&str], remove: &[&str]) -> Change {
        Change {
            add: s(add),
            remove: s(remove),
        }
    }

    fn press(r: &str) -> Action {
        Action::Press(r.to_owned())
    }

    fn pick(v: &[&str]) -> Action {
        Action::Pick(s(v))
    }

    #[test]
    fn multiple_presses_toggle() {
        let m = menu(Mode::Multiple);
        assert_eq!(plan(&m, &s(&["X"]), &press("R")), Ok(change(&["R"], &[])));
        assert_eq!(plan(&m, &s(&["R"]), &press("R")), Ok(change(&[], &["R"])));
    }

    #[test]
    fn single_press_swaps() {
        let m = menu(Mode::Single);
        assert_eq!(
            plan(&m, &s(&["R", "X"]), &press("G")),
            Ok(change(&["G"], &["R"]))
        );
        assert_eq!(plan(&m, &s(&["G"]), &press("G")), Ok(change(&[], &["G"])));
        assert_eq!(plan(&m, &s(&[]), &press("B")), Ok(change(&["B"], &[])));
    }

    #[test]
    fn add_only_and_remove_only_presses() {
        let add = menu(Mode::AddOnly);
        assert_eq!(plan(&add, &s(&[]), &press("R")), Ok(change(&["R"], &[])));
        assert_eq!(plan(&add, &s(&["R"]), &press("R")), Ok(Change::default()));
        let rem = menu(Mode::RemoveOnly);
        assert_eq!(plan(&rem, &s(&["R"]), &press("R")), Ok(change(&[], &["R"])));
        assert_eq!(plan(&rem, &s(&[]), &press("R")), Ok(Change::default()));
    }

    #[test]
    fn multiple_pick_is_the_wanted_set() {
        let m = menu(Mode::Multiple);
        assert_eq!(
            plan(&m, &s(&["R", "G", "X"]), &pick(&["G", "B"])),
            Ok(change(&["B"], &["R"]))
        );
        assert_eq!(plan(&m, &s(&["R"]), &pick(&[])), Ok(change(&[], &["R"])));
    }

    #[test]
    fn single_pick_keeps_one() {
        let m = menu(Mode::Single);
        assert_eq!(
            plan(&m, &s(&["R"]), &pick(&["G"])),
            Ok(change(&["G"], &["R"]))
        );
        assert_eq!(plan(&m, &s(&["G"]), &pick(&["G"])), Ok(Change::default()));
        assert_eq!(plan(&m, &s(&["G"]), &pick(&[])), Ok(change(&[], &["G"])));
    }

    #[test]
    fn add_only_and_remove_only_picks() {
        let add = menu(Mode::AddOnly);
        assert_eq!(
            plan(&add, &s(&["R"]), &pick(&["G"])),
            Ok(change(&["G"], &[]))
        );
        let rem = menu(Mode::RemoveOnly);
        assert_eq!(
            plan(&rem, &s(&["R", "G"]), &pick(&["G", "B"])),
            Ok(change(&[], &["G"]))
        );
    }

    #[test]
    fn required_role_and_strays() {
        let mut m = menu(Mode::Multiple);
        m.required_role = Some("VIP".to_owned());
        assert_eq!(
            plan(&m, &s(&[]), &press("R")),
            Err(Refusal::NeedsRole("VIP".to_owned()))
        );
        assert!(plan(&m, &s(&["VIP"]), &press("R")).is_ok());
        assert_eq!(
            plan(&m, &s(&["VIP"]), &press("Z")),
            Err(Refusal::NotOnMenu("Z".to_owned()))
        );
        assert_eq!(
            plan(&m, &s(&["VIP"]), &pick(&["R", "Z"])),
            Err(Refusal::NotOnMenu("Z".to_owned()))
        );
    }

    #[test]
    fn the_maximum_holds() {
        let mut m = menu(Mode::Multiple);
        m.max = Some(2);
        assert_eq!(
            plan(&m, &s(&["R", "G"]), &press("B")),
            Err(Refusal::TooMany(2))
        );
        // Taking one off is always fine, and a swap within the limit too.
        assert!(plan(&m, &s(&["R", "G"]), &press("G")).is_ok());
        assert_eq!(
            plan(&m, &s(&["R", "G"]), &pick(&["R", "B"])),
            Ok(change(&["B"], &["G"]))
        );
        assert_eq!(
            plan(&m, &s(&[]), &pick(&["R", "G", "B"])),
            Err(Refusal::TooMany(2))
        );
    }

    #[test]
    fn select_sizes() {
        let mut m = menu(Mode::Multiple);
        assert_eq!(m.select_max(), 3);
        m.max = Some(2);
        assert_eq!(m.select_max(), 2);
        m.mode = Mode::Single;
        assert_eq!(m.select_max(), 1);
        m.mode = Mode::RemoveOnly;
        assert_eq!(m.select_max(), 3);
    }

    #[test]
    fn forgetting_a_role() {
        let mut m = menu(Mode::Multiple);
        m.required_role = Some("G".to_owned());
        assert!(m.forget_role("G"));
        assert!(!m.has("G"));
        assert!(m.required_role.is_none());
        assert!(!m.forget_role("G"));
    }

    #[test]
    fn checks() {
        assert_eq!(title("  Colors "), Ok("Colors".to_owned()));
        assert!(title(" ").is_err());
        assert!(title(&"x".repeat(101)).is_err());
        assert_eq!(emoji(" 🔵 "), Ok("🔵".to_owned()));
        assert!(emoji("a b").is_err());
        assert_eq!(Mode::parse("add-only"), Some(Mode::AddOnly));
        assert_eq!(Style::parse("both"), Some(Style::Both));
        assert_eq!(Style::Both.capacity(), MAX_ROLES_BOTH);
    }

    #[test]
    fn stored_form_is_stable() {
        let m = menu(Mode::AddOnly);
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("\"mode\":\"add-only\""), "{json}");
        let back: Menu = serde_json::from_str(&json).unwrap();
        assert_eq!(back, m);
        // Older or hand-trimmed records read with defaults.
        let min: Menu = serde_json::from_str(r#"{"id":2,"title":"T","channel":"C"}"#).unwrap();
        assert_eq!(min.mode, Mode::Multiple);
        assert!(min.roles.is_empty());
    }
}
