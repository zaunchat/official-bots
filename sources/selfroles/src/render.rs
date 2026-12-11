//! The menu message: an embed that lists the roles and says how to pick, and the buttons
//! and/or select members pick with.

use zaun_bot::mention;
use zaun_bot::prelude::*;
use zaun_bot::text::truncate;

use crate::components::{pick, press};
use crate::model::{Menu, Mode, Style};

/// The embed's accent.
const COLOR: u32 = 0x005B_8DEF;

/// The whole menu message.
#[must_use]
pub fn menu(m: &Menu) -> CreateMessage {
    let mut message = CreateMessage::new().embed(embed(m));
    for row in rows(m) {
        message = message.row(row);
    }
    message
}

/// The embed: title, description, one line per role, and the rules.
#[must_use]
pub fn embed(m: &Menu) -> CreateEmbed {
    let mut lines = Vec::new();
    if let Some(d) = &m.description {
        lines.push(d.clone());
        lines.push(String::new());
    }
    if m.roles.is_empty() {
        lines.push("No roles yet: add some with `/roles menu add`.".to_owned());
    } else {
        for e in &m.roles {
            let mut line = String::new();
            if let Some(emoji) = &e.emoji {
                line.push_str(emoji);
                line.push(' ');
            }
            line.push_str(&format!("**{}**", e.shown()));
            if let Some(d) = &e.description {
                line.push_str(" · ");
                line.push_str(d);
            }
            lines.push(line);
        }
    }
    lines.push(String::new());
    lines.push(m.mode.describe().to_owned());
    if let Some(r) = &m.required_role {
        lines.push(format!("Only for members with {}.", mention::role(r)));
    }
    if let Some(max) = m.max
        && m.mode != Mode::Single
    {
        lines.push(format!("Up to {max} of these at once."));
    }
    CreateEmbed::new()
        .title(truncate(&m.title, 256))
        .description(truncate(&lines.join("\n"), 4000))
        .color(COLOR)
        .footer(format!("Role menu #{}", m.id))
}

/// The rows of buttons and the select.
#[must_use]
pub fn rows(m: &Menu) -> Vec<CreateActionRow> {
    if m.roles.is_empty() {
        return Vec::new();
    }
    let mut rows = Vec::new();
    if matches!(m.style, Style::Buttons | Style::Both) {
        for chunk in m.roles.chunks(5).take(m.style.capacity() / 5) {
            let buttons = chunk.iter().map(|e| {
                let b = CreateButton::secondary(
                    press::custom_id(m.id, &e.role_id),
                    truncate(e.shown(), 80),
                );
                match &e.emoji {
                    Some(emoji) => b.emoji(emoji.clone()),
                    None => b,
                }
            });
            rows.push(CreateActionRow::buttons(buttons));
        }
    }
    if matches!(m.style, Style::Select | Style::Both) {
        rows.push(CreateActionRow::select(select(m)));
    }
    rows
}

/// The select: every role, with its emoji and description.
#[must_use]
pub fn select(m: &Menu) -> CreateSelectMenu {
    let mut select = CreateSelectMenu::string_options(
        pick::custom_id(m.id),
        m.roles
            .iter()
            .take(m.style.capacity())
            .map(|e| (truncate(e.shown(), 100), e.role_id.clone())),
    )
    .placeholder(match m.mode {
        Mode::Single => "Pick your role",
        Mode::RemoveOnly => "Pick roles to give up",
        Mode::Multiple | Mode::AddOnly => "Pick your roles",
    })
    .range(0, m.select_max());
    if let CreateSelectMenu::Strings(s) = &mut select {
        for (option, e) in s.options.iter_mut().zip(&m.roles) {
            option.emoji.clone_from(&e.emoji);
            option.description = e.description.as_deref().map(|d| truncate(d, 100));
        }
    }
    select
}

/// One line about a menu for `/roles menu list` and suggestions.
#[must_use]
pub fn line(m: &Menu) -> String {
    let posted = if m.message.is_some() {
        format!("in {}", mention::channel(&m.channel))
    } else {
        "not posted".to_owned()
    };
    format!(
        "#{} {} · {} · {} · {}",
        m.id,
        m.title,
        zaun_bot::text::plural(m.roles.len(), "role", "roles"),
        m.mode.name(),
        posted
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Entry;
    use zaun_bot::types::{Component, RowItem};

    fn menu_of(n: usize, style: Style) -> Menu {
        Menu {
            id: 4,
            title: "Colors".to_owned(),
            description: Some("Pick a color".to_owned()),
            mode: Mode::Multiple,
            style,
            required_role: Some("VIP".to_owned()),
            max: Some(2),
            channel: "C".to_owned(),
            message: Some("M".to_owned()),
            roles: (0..n)
                .map(|i| Entry {
                    role_id: format!("R{i}"),
                    name: format!("Role {i}"),
                    label: (i == 0).then(|| "First".to_owned()),
                    emoji: Some("🔵".to_owned()),
                    description: Some("desc".to_owned()),
                })
                .collect(),
        }
    }

    fn items(m: &Menu) -> Vec<RowItem> {
        let body = menu(m).build();
        body.components
            .into_iter()
            .flat_map(|c| match c {
                Component::ActionRow(r) => r.components,
                _ => Vec::new(),
            })
            .collect()
    }

    #[test]
    fn buttons_carry_the_menu_and_role() {
        let m = menu_of(7, Style::Buttons);
        let body = menu(&m).build();
        assert_eq!(body.components.len(), 2, "two rows for 7 buttons");
        let ids: Vec<String> = items(&m)
            .into_iter()
            .filter_map(|i| match i {
                RowItem::Button(b) => b.custom_id,
                _ => None,
            })
            .collect();
        assert_eq!(ids.len(), 7);
        assert_eq!(ids[0], "r:4:R0");
    }

    #[test]
    fn the_select_lists_every_role() {
        let m = menu_of(3, Style::Select);
        let selects: Vec<_> = items(&m)
            .into_iter()
            .filter_map(|i| match i {
                RowItem::StringSelect(s) => Some(s),
                _ => None,
            })
            .collect();
        assert_eq!(selects.len(), 1);
        let s = &selects[0];
        assert_eq!(s.custom_id, "s:4");
        assert_eq!(s.options.len(), 3);
        assert_eq!(s.options[0].label, "First");
        assert_eq!(s.options[1].emoji.as_deref(), Some("🔵"));
        assert_eq!((s.min_values, s.max_values), (Some(0), Some(2)));
    }

    #[test]
    fn both_fits_in_five_rows() {
        let m = menu_of(20, Style::Both);
        assert_eq!(menu(&m).build().components.len(), 5);
    }

    #[test]
    fn an_empty_menu_says_how_to_fill_it() {
        let m = menu_of(0, Style::Both);
        let body = menu(&m).build();
        assert!(body.components.is_empty());
        let d = body.embeds[0].description.clone().unwrap_or_default();
        assert!(d.contains("/roles menu add"), "{d}");
        assert!(d.contains("<@&VIP>"), "{d}");
        assert!(d.contains("Up to 2"), "{d}");
    }
}
