//! The slash commands. Each file holds one command: its definition (`definition`) and what it
//! does (`run`). To add a command, add a file and route it in [`router`] below.
//!
//! Also here: the one way a command answers in the channel. A refusal is the handler's `Err`,
//! which the router says only to whoever used the command.

mod choose;
mod flip;
mod number;
mod roll;

use zaun_bot::framework::Router;
use zaun_bot::prelude::*;

use crate::Dice;

/// Every command the bot offers, in the order the host shows them in the command picker, each
/// with the handler that runs it.
pub fn router() -> Router<Dice> {
    Router::new()
        .command(roll::definition(), roll::run)
        .command(flip::definition(), flip::run)
        .command(choose::definition(), choose::run)
        .command(number::definition(), number::run)
}

/// Answers in the channel, for everyone to see.
fn answer(command: &CommandInteraction, text: String) {
    let _ = command.reply(text);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    /// The command definitions the bot registers, as they were before the port to the SDK's
    /// framework: names, descriptions, options and permissions must not change. Regenerate
    /// with `UPDATE_SNAPSHOTS=1 cargo test` only for an intended change.
    #[test]
    fn definitions_match_the_snapshot() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/commands/commands.snap");
        let now = format!("{:#?}\n", super::router().commands());
        if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
            std::fs::write(path, &now).unwrap();
        }
        assert_eq!(now, std::fs::read_to_string(path).unwrap());
    }

    /// `/flip` through the router answers once, in the channel (not ephemerally), via the
    /// interaction object (the fake host records the call).
    #[test]
    fn flip_answers_in_the_channel() {
        use zaun_bot::testing;
        use zaun_bot::types::{CommandData, CommandKind, Member, Resolved};
        use zaun_bot::{CommandInteraction, Context, Interaction, InteractionContext};

        testing::reset();
        let ctx = InteractionContext {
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
        };
        let data = CommandData {
            command_id: "CMD".to_owned(),
            name: "flip".to_owned(),
            kind: CommandKind::ChatInput,
            group: None,
            sub_command: None,
            options: vec![],
            resolved: Resolved {
                members: vec![],
                roles: vec![],
                channels: vec![],
                messages: vec![],
                attachments: vec![],
            },
            target_id: None,
        };
        let interaction = Interaction::Command(CommandInteraction::new(ctx, data));
        let unrouted = super::router().dispatch(&mut crate::Dice, &Context::default(), interaction);
        assert!(unrouted.is_none());
        let calls = testing::calls();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert_eq!(calls[0].name, "interactions.respond");
        let response = &calls[0].args[1];
        assert!(
            response.contains("Heads") || response.contains("Tails"),
            "{response}"
        );
        assert!(response.contains("flags: MessageFlags(0x0)"), "{response}");
    }
}
