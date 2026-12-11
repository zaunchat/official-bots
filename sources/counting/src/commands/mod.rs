//! The slash commands, routed by the SDK's framework (`zaun_bot::framework`). Each file holds
//! one command: its definition (`definition`) and its handlers. To add a command, add a file
//! and route it below.

mod counting;
mod counting_admin;

use zaun_bot::framework::Router;

use crate::Counting;

/// Every command the bot offers (the host shows them in the command picker), each routed to
/// its handler; `/counting-admin` has one per sub-command.
pub fn router() -> Router<Counting> {
    Router::new()
        .command(counting::definition(), counting::run)
        .define(counting_admin::definition())
        .on("counting-admin set-channel", counting_admin::set_channel)
        .on("counting-admin reset", counting_admin::reset)
        .on("counting-admin set-count", counting_admin::set_count)
        .on("counting-admin off", counting_admin::off)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use std::cell::RefCell;
    use std::rc::Rc;

    use zaun_bot::types::{
        CommandData, CommandKind, Member, OptionKind, OptionValue, ReceivedOption, Resolved,
    };
    use zaun_bot::{CommandInteraction, Context, Interaction, InteractionContext};

    use crate::Counting;

    /// The definitions the host receives, against `commands.snap` (written from the bot before
    /// it moved to the SDK's framework): a difference here is a difference members see.
    /// `UPDATE_SNAPSHOTS=1 cargo test` rewrites the file after an intended change.
    #[test]
    fn definitions_match_the_snapshot() {
        let now = format!("{:#?}\n", super::router().commands());
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/commands/commands.snap");
        if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
            let _ = std::fs::write(path, &now);
        }
        assert_eq!(now, std::fs::read_to_string(path).unwrap_or_default());
    }

    fn ctx() -> InteractionContext {
        InteractionContext {
            id: "I".to_owned(),
            bot_id: "BOT".to_owned(),
            channel_id: "C".to_owned(),
            member: Member {
                member_id: "M".to_owned(),
                display_name: "Sam".to_owned(),
                role_ids: vec![],
                joined_at: 0,
                bot_id: None,
                voice_channel: None,
                status_text: None,
                status_emoji: None,
            },
            app_permissions: 0,
            locale: None,
            message: None,
            created_at: 0,
        }
    }

    fn run(data: CommandData) -> Interaction {
        Interaction::Command(CommandInteraction::new(ctx(), data))
    }

    fn admin(sub: &str, options: Vec<(&str, OptionKind, OptionValue)>) -> CommandData {
        CommandData {
            command_id: "CMD".to_owned(),
            name: "counting-admin".to_owned(),
            kind: CommandKind::ChatInput,
            group: None,
            sub_command: Some(sub.to_owned()),
            options: options
                .into_iter()
                .map(|(name, kind, value)| ReceivedOption {
                    name: name.to_owned(),
                    kind,
                    value,
                    focused: false,
                })
                .collect(),
            resolved: Resolved {
                members: vec![],
                roles: vec![],
                channels: vec![],
                messages: vec![],
                attachments: vec![],
            },
            target_id: None,
        }
    }

    /// The answers a refused sub-command gives (they come before any host call), and that an
    /// unknown sub-command is left alone, as before the framework.
    #[test]
    fn refusals_answer_as_before() {
        let said = Rc::new(RefCell::new(Vec::<String>::new()));
        let log = said.clone();
        let mut router =
            super::router().on_error(move |_, e| log.borrow_mut().push(e.message().to_owned()));
        let mut bot = Counting::default();
        let count = |n| vec![("count", OptionKind::Integer, OptionValue::Integer(n))];
        for cmd in [
            admin("set-count", count(-1)),
            admin("set-count", count(1_000_000_000_001)),
            admin("set-count", vec![]),
            admin("set-channel", vec![]),
        ] {
            assert!(
                router
                    .dispatch(&mut bot, &Context::default(), run(cmd))
                    .is_none()
            );
        }
        assert_eq!(
            *said.borrow(),
            [
                "Pick a count from 0 to 1000000000000.",
                "Pick a count from 0 to 1000000000000.",
                "Pick a count from 0 to 1000000000000.",
                "Pick a channel.",
            ]
        );
        assert_eq!(bot.game, crate::game::Game::default());
        assert!(
            router
                .dispatch(&mut bot, &Context::default(), run(admin("other", vec![])))
                .is_some()
        );
    }
}
