//! `/voicerooms`: the staff set up "join to create" hubs and how rooms behave. Offered to
//! members who can manage channels (`default_member_permissions`); the owner can give it to
//! another role in the bot's command permissions. Answers are shown only to whoever asked.

pub mod hub;
pub mod settings;
pub mod status;

use zaun_bot::prelude::*;

use crate::model::{COOLDOWN, GRACE, MAX_LIMIT, RESERVE};

pub const NAME: &str = "voicerooms";

/// A seconds option within `bounds`.
fn seconds(name: &str, what: &str, bounds: (u32, u32, u32)) -> CreateCommandOption {
    CreateCommandOption::integer(name, what).range(f64::from(bounds.1), f64::from(bounds.2))
}

pub fn definition() -> CreateCommand {
    CreateCommand::new(
        NAME,
        "Set up voice channels that make each member a room of their own",
    )
    .needs(Permissions::MANAGE_CHANNELS)
    .sub_command(
        CreateSubCommand::new(
            "hub-add",
            "Make a voice channel a hub: joining it makes a room",
        )
        .option(
            CreateCommandOption::channel("channel", "The voice channel members join")
                .channel_types(["voice"])
                .required(),
        )
        .option(
            CreateCommandOption::channel(
                "category",
                "Where new rooms go (the hub's own category if empty)",
            )
            .channel_types(["category"]),
        )
        .option(
            CreateCommandOption::string(
                "template",
                "How rooms are named; {name} is the member's name",
            )
            .length(1, 100),
        )
        .option(
            CreateCommandOption::integer("limit", "The user limit rooms start with (0: none)")
                .range(0.0, f64::from(MAX_LIMIT)),
        ),
    )
    .sub_command(
        CreateSubCommand::new("hub-remove", "Stop a voice channel making rooms").option(
            CreateCommandOption::channel("channel", "The hub")
                .channel_types(["voice"])
                .required(),
        ),
    )
    .sub_command(
        CreateSubCommand::new("settings", "How rooms are named and when they go")
            .option(
                CreateCommandOption::string(
                    "template",
                    "How rooms are named; {name} is the member's name",
                )
                .length(1, 100),
            )
            .option(seconds(
                "empty-seconds",
                "How long an empty room stays before it is deleted (5 to 3600)",
                GRACE,
            ))
            .option(seconds(
                "wait-seconds",
                "How long a room waits for a member I couldn't move into it (15 to 600)",
                RESERVE,
            ))
            .option(seconds(
                "cooldown-seconds",
                "How long a member waits between two new rooms (0 to 3600)",
                COOLDOWN,
            ))
            .option(
                CreateCommandOption::channel(
                    "notice-channel",
                    "Where I tell members their room is ready when I can't move them",
                )
                .channel_types(["text", "announcement"]),
            )
            .option(CreateCommandOption::boolean(
                "no-notice",
                "Post no notices at all",
            )),
    )
    .sub_command(CreateSubCommand::new(
        "status",
        "The hubs, what I lack to run them, the settings and the rooms open now",
    ))
    .sub_command(CreateSubCommand::new(
        "check",
        "Check every room against who is in it now",
    ))
}

/// Answers whoever asked, only to them.
pub fn tell(command: &CommandInteraction, text: impl Into<String>) {
    let _ = command.reply(CreateReply::from(text.into()).ephemeral(true));
}
