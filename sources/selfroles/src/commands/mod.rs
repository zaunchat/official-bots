//! The slash command and the router. `/roles` is a folder holding its definition and one file
//! per sub-command. To add a sub-command, add its file and route it in [`router`].

pub mod roles;

use zaun_bot::framework::Router;

use crate::SelfRoles;
use crate::components::{pick, press};

/// Every command the bot offers, each sub-command's handler, the suggestions for `menu`, and
/// the menus' buttons and selects.
pub fn router() -> Router<SelfRoles> {
    Router::new()
        .define(roles::definition())
        .on("roles menu create", roles::create::run)
        .on("roles menu add", roles::add::run)
        .on("roles menu remove", roles::remove::run)
        .on("roles menu edit", roles::edit::run)
        .on("roles menu delete", roles::delete::run)
        .on("roles menu list", roles::list::run)
        .on("roles menu repost", roles::repost::run)
        .on("roles allow-dangerous", roles::dangerous::allow)
        .on("roles disallow-dangerous", roles::dangerous::disallow)
        .autocomplete("roles menu", roles::autocomplete)
        .component(press::NAME, press::run)
        .component(pick::NAME, pick::run)
}

#[cfg(test)]
mod tests {
    /// The definitions the host registers; a change here changes what members see.
    #[test]
    fn definitions_are_unchanged() {
        let now = format!("{:#?}", super::router().commands());
        assert_eq!(now, include_str!("commands.snap"));
    }
}
