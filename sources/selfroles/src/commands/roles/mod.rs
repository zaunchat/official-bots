//! `/roles`: role menus members pick their own roles from. `menu create` posts one, `menu add`
//! and `menu remove` change its roles, `menu edit` its rules, `menu delete`, `menu list` and
//! `menu repost` manage them; `allow-dangerous` and `disallow-dangerous` are the community
//! owner's alone. Offered to members who can manage roles (`default_member_permissions`), since
//! a menu hands out roles as they could by hand; the owner can give it to another role in the
//! bot's command permissions. Every answer is shown only to whoever asked.

pub mod add;
pub mod create;
pub mod dangerous;
pub mod delete;
pub mod edit;
pub mod list;
pub mod remove;
pub mod repost;

use zaun_bot::prelude::*;
use zaun_bot::text::truncate;

use crate::model::{MAX_DESCRIPTION, MAX_ROLES, MAX_TITLE, Menu};
use crate::{SelfRoles, render};

pub const NAME: &str = "roles";

/// The `menu` option: a menu's number, with suggestions.
fn menu_option() -> CreateCommandOption {
    CreateCommandOption::integer("menu", "The menu's number")
        .required()
        .range(1.0, f64::from(u32::MAX))
        .autocomplete()
}

fn mode_option() -> CreateCommandOption {
    CreateCommandOption::string("mode", "How members pick (multiple if empty)")
        .choice("Multiple: any number, press again to remove", "multiple")
        .choice("Single: one at a time, picking another swaps it", "single")
        .choice("Add only: roles are given, never taken back", "add-only")
        .choice("Remove only: members give roles up", "remove-only")
}

fn style_option() -> CreateCommandOption {
    CreateCommandOption::string("style", "What members pick with (buttons if empty)")
        .choice("Buttons", "buttons")
        .choice("Select menu", "select")
        .choice("Both (up to 20 roles)", "both")
}

fn title_option(required: bool) -> CreateCommandOption {
    let o = CreateCommandOption::string("title", "The menu's title")
        .length(1, u16::try_from(MAX_TITLE).unwrap_or(100));
    if required { o.required() } else { o }
}

fn description_option() -> CreateCommandOption {
    CreateCommandOption::string("description", "Text above the roles")
        .length(1, u16::try_from(MAX_DESCRIPTION).unwrap_or(1000))
}

fn max_option() -> CreateCommandOption {
    CreateCommandOption::integer("max", "The most of this menu's roles one member may hold")
        .range(1.0, f64::from(u32::try_from(MAX_ROLES).unwrap_or(25)))
}

fn channel_option(what: &str) -> CreateCommandOption {
    CreateCommandOption::channel("channel", what).channel_types(["text", "announcement"])
}

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Role menus members pick their own roles from")
        .needs(Permissions::MANAGE_ROLES)
        .group(
            CreateSubCommandGroup::new("menu", "Role menus")
                .sub_command(
                    CreateSubCommand::new("create", "Post a new role menu")
                        .option(title_option(true))
                        .option(description_option())
                        .option(mode_option())
                        .option(style_option())
                        .option(CreateCommandOption::role(
                            "required-role",
                            "Only members with this role may use the menu",
                        ))
                        .option(max_option())
                        .option(channel_option("Where to post it (this channel if empty)")),
                )
                .sub_command(
                    CreateSubCommand::new("add", "Add a role to a menu, or change how it shows")
                        .option(menu_option())
                        .option(CreateCommandOption::role("role", "The role").required())
                        .option(
                            CreateCommandOption::string(
                                "label",
                                "Its name on the menu (the role's name if empty)",
                            )
                            .length(1, 80),
                        )
                        .option(
                            CreateCommandOption::string("emoji", "An emoji beside it")
                                .length(1, 32),
                        )
                        .option(
                            CreateCommandOption::string("description", "A few words about it")
                                .length(1, 100),
                        ),
                )
                .sub_command(
                    CreateSubCommand::new("remove", "Take a role off a menu")
                        .option(menu_option())
                        .option(CreateCommandOption::role("role", "The role").required()),
                )
                .sub_command(
                    CreateSubCommand::new("edit", "Change a menu's title, text or rules")
                        .option(menu_option())
                        .option(title_option(false))
                        .option(description_option())
                        .option(mode_option())
                        .option(style_option())
                        .option(CreateCommandOption::role(
                            "required-role",
                            "Only members with this role may use the menu",
                        ))
                        .option(max_option())
                        .option(
                            CreateCommandOption::string("clear", "Take something off the menu")
                                .choice("The description", "description")
                                .choice("The required role", "required-role")
                                .choice("The maximum", "max"),
                        ),
                )
                .sub_command(
                    CreateSubCommand::new("delete", "Delete a menu and its message")
                        .option(menu_option()),
                )
                .sub_command(CreateSubCommand::new("list", "The role menus"))
                .sub_command(
                    CreateSubCommand::new("repost", "Post a menu again, here or elsewhere")
                        .option(menu_option())
                        .option(channel_option("Where to post it (where it was if empty)")),
                ),
        )
        .sub_command(
            CreateSubCommand::new(
                "allow-dangerous",
                "Owner only: let menus hand out a role with powerful permissions",
            )
            .option(CreateCommandOption::role("role", "The role").required()),
        )
        .sub_command(
            CreateSubCommand::new(
                "disallow-dangerous",
                "Owner only: stop menus handing out a powerful role",
            )
            .option(CreateCommandOption::role("role", "The role").required()),
        )
}

/// Answers whoever asked, only to them.
fn tell(command: &CommandInteraction, text: impl Into<String>) -> Result {
    command.reply(CreateReply::from(text.into()).ephemeral(true))?;
    Ok(())
}

/// The menu the `menu` option names.
fn menu_of(bot: &SelfRoles, command: &CommandInteraction) -> Result<Menu, Error> {
    let id: u32 = command.get("menu").ok_or("Pick a menu.")?;
    bot.db.load(id).ok_or_else(|| {
        format!("There is no role menu #{id}. `/roles menu list` shows them.").into()
    })
}

/// Suggestions for `menu`: the menus whose line holds what is typed.
pub fn autocomplete(bot: &mut SelfRoles, _: &Context, i: &AutocompleteInteraction) -> Vec<Choice> {
    let query = i.query().to_lowercase();
    bot.db
        .all()
        .iter()
        .rev()
        .map(|m| (m.id, render::line(m)))
        .filter(|(_, line)| line.to_lowercase().contains(&query))
        .take(25)
        .map(|(id, line)| Choice {
            name: truncate(&line, 100),
            name_localizations: Vec::new(),
            value: ChoiceValue::Integer(i64::from(id)),
        })
        .collect()
}
