//! The slash commands and the buttons, routed by the SDK's framework (`zaun_bot::framework`).
//! Each file holds one command: its definition (`definition`) and its handler (`run`); the
//! buttons are in `components/`. To add a command, add a file and route it below.

mod poll;

use zaun_bot::framework::Router;

use crate::PollBot;
use crate::components::{close, vote};

/// Every command the bot offers (the host shows them in the command picker), and the buttons,
/// by the name their `custom_id` starts with, each routed to its handler.
pub fn router() -> Router<PollBot> {
    Router::new()
        .command(poll::definition(), poll::run)
        .component(close::NAME, close::run)
        .component(vote::NAME, vote::run)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use zaun_bot::framework::Router;
    use zaun_bot::types::{
        CommandData, CommandKind, ComponentData, Member, OptionKind, OptionValue, ReceivedOption,
        Resolved,
    };
    use zaun_bot::{
        CommandInteraction, ComponentInteraction, Context, Interaction, InteractionContext,
    };

    use crate::PollBot;
    use crate::components::{close, vote};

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

    fn resolved() -> Resolved {
        Resolved {
            members: vec![],
            roles: vec![],
            channels: vec![],
            messages: vec![],
            attachments: vec![],
        }
    }

    fn poll(question: &str, options: &str) -> CommandData {
        let text = |name: &str, t: &str| ReceivedOption {
            name: name.to_owned(),
            kind: OptionKind::String,
            value: OptionValue::Text(t.to_owned()),
            focused: false,
        };
        CommandData {
            command_id: "CMD".to_owned(),
            name: "poll".to_owned(),
            kind: CommandKind::ChatInput,
            group: None,
            sub_command: None,
            options: vec![text("question", question), text("options", options)],
            resolved: resolved(),
            target_id: None,
        }
    }

    fn click(custom_id: &str) -> ComponentData {
        ComponentData {
            custom_id: custom_id.to_owned(),
            component_type: 2,
            values: vec![],
            resolved: resolved(),
        }
    }

    fn command(data: CommandData) -> Interaction {
        Interaction::Command(CommandInteraction::new(ctx(), data))
    }

    fn button(id: &str) -> Interaction {
        Interaction::Button(ComponentInteraction::new(ctx(), click(id)))
    }

    fn router(said: &Rc<RefCell<Vec<String>>>) -> Router<PollBot> {
        let log = said.clone();
        super::router().on_error(move |_, e| log.borrow_mut().push(e.message().to_owned()))
    }

    /// The answers a refused `/poll` gives (they come before any host call), as before the
    /// framework.
    #[test]
    fn refusals_answer_as_before() {
        let said = Rc::default();
        let mut router = router(&said);
        for cmd in [poll("  ", ""), poll("Lunch?", "pizza")] {
            assert!(
                router
                    .dispatch(&mut PollBot, &Context::default(), command(cmd))
                    .is_none()
            );
        }
        assert_eq!(
            *said.borrow(),
            [
                "Ask a question, like /poll question: Where should we eat?",
                "I can't start that poll: give at least two options, separated by commas.",
            ]
        );
    }

    /// The buttons' ids are routed by their old prefixes; ids without a poll are ignored
    /// quietly, and others are left to the bot, as before the framework.
    #[test]
    fn buttons_keep_their_ids() {
        assert_eq!(vote::custom_id("P", 3), "v:P:3");
        assert_eq!(close::custom_id("P"), "c:P");
        let said = Rc::default();
        let mut router = router(&said);
        for id in ["v", "c", "v:P", "v:P:x"] {
            assert!(
                router
                    .dispatch(&mut PollBot, &Context::default(), button(id))
                    .is_none()
            );
        }
        assert!(said.borrow().is_empty());
        for id in ["x:P", "vote:P:1", "close:P"] {
            assert!(
                router
                    .dispatch(&mut PollBot, &Context::default(), button(id))
                    .is_some()
            );
        }
    }
}
