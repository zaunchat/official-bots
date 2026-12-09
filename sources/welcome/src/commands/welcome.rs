//! `/welcome`: sets up how new members are welcomed. Picks the welcome channel, writes the
//! channel message and the optional direct message, shows the settings, sends a test welcome,
//! or turns welcomes off. Offered to members who can manage the community
//! (`default_member_permissions`); every answer is shown only to whoever asked.

use zaun_bot::prelude::*;
use zaun_bot::types::{OptionKind, OptionValue};

use crate::Welcome;
use crate::settings::{self, Settings};

pub const NAME: &str = "welcome";
/// `MANAGE_COMMUNITY`: only members who can edit the community see `/welcome`.
const MANAGE_COMMUNITY: u64 = 1 << 3;

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Set up how new members are welcomed")
        .default_member_permissions(MANAGE_COMMUNITY)
        .sub_command(
            SubCommand::new("channel", "Welcome new members in this channel").option(
                CommandOptionBuilder::new(OptionKind::Channel, "channel", "Where to post welcomes")
                    .required(),
            ),
        )
        .sub_command(
            SubCommand::new(
                "message",
                "Write the welcome message ({member} mentions them, {name} is their name)",
            )
            .option(
                CommandOptionBuilder::new(OptionKind::String, "text", "The message")
                    .required()
                    .length(1, 1500),
            ),
        )
        .sub_command(
            SubCommand::new(
                "dm",
                "Also send new members a direct message (leave empty to stop)",
            )
            .option(
                CommandOptionBuilder::new(OptionKind::String, "text", "The direct message")
                    .length(1, 1500),
            ),
        )
        .sub_command(SubCommand::new("show", "Show the settings"))
        .sub_command(SubCommand::new(
            "test",
            "Welcome yourself, to see how it looks",
        ))
        .sub_command(SubCommand::new("off", "Stop welcoming new members"))
        .build()
}

/// Runs a sub-command. The ones that change the settings work on a copy, which is stored and
/// then used; the owner's answer says what changed.
pub fn run(bot: &mut Welcome, ctx: &Context, command: &CommandData) {
    let mut next = bot.settings.clone();
    let answer = match command.sub_command.as_deref().unwrap_or_default() {
        "channel" => set_channel(&mut next, command),
        "message" => match set_message(&mut next, command) {
            Ok(answer) => answer,
            Err(problem) => {
                let _ = ctx.reply_ephemeral(problem);
                return;
            }
        },
        "dm" => match set_dm(&mut next, command) {
            Ok(answer) => answer,
            Err(problem) => {
                let _ = ctx.reply_ephemeral(problem);
                return;
            }
        },
        "show" => {
            let _ = ctx.reply_ephemeral(describe(&bot.settings));
            return;
        }
        "test" => {
            test(bot, ctx);
            return;
        }
        "off" => off(&mut next),
        _ => return,
    };
    match bot.save(next) {
        Ok(()) => {
            let _ = ctx.reply_ephemeral(answer);
        }
        Err(code) => {
            log_info!("settings not saved: {code}");
            let _ =
                ctx.reply_ephemeral("I couldn't save that (my storage is not granted or full).");
        }
    }
}

fn set_channel(next: &mut Settings, command: &CommandData) -> String {
    let Some(OptionValue::Id(id)) = command.value("channel") else {
        return "Pick a channel.".to_owned();
    };
    // The host resolves the picked channel; its name is kept for messages to the owner (bots
    // cannot look a channel up later).
    next.channel_name = command
        .resolved
        .channels
        .iter()
        .find(|c| &c.channel_id == id)
        .map(|c| c.name.clone());
    next.channel = Some(id.clone());
    format!("New members will be welcomed in {}.", next.channel_label())
}

fn set_message(next: &mut Settings, command: &CommandData) -> Result<String, String> {
    let text = settings::check_message(command.str("text").unwrap_or(""))
        .map_err(|why| format!("I can't use that message: {why}."))?;
    next.message = Some(text);
    Ok("The welcome message is saved. Try it with /welcome test.".to_owned())
}

fn set_dm(next: &mut Settings, command: &CommandData) -> Result<String, String> {
    let Some(text) = command.str("text") else {
        next.dm = None;
        return Ok("New members won't get a direct message.".to_owned());
    };
    let text =
        settings::check_message(text).map_err(|why| format!("I can't use that message: {why}."))?;
    next.dm = Some(text);
    Ok(
        "New members will also get this direct message (unless they turned off messages from bots)."
            .to_owned(),
    )
}

/// Turns welcomes off, keeping the channel message for later.
fn off(next: &mut Settings) -> String {
    *next = Settings {
        message: next.message.take(),
        ..Settings::default()
    };
    "Welcomes are off. Your message is kept for when you pick a channel again.".to_owned()
}

/// Welcomes whoever asked in the welcome channel, so the owner sees how it looks.
fn test(bot: &Welcome, ctx: &Context) {
    let me = &ctx.member;
    let Some(channel) = bot.settings.channel.as_deref() else {
        let _ = ctx.reply_ephemeral("Pick a welcome channel first with /welcome channel.");
        return;
    };
    let sent = zaun_bot::messages::send(
        channel,
        &bot.channel_welcome(&me.member_id, &me.display_name).build(),
        None,
    );
    let name = bot.settings.channel_label();
    let note = match sent {
        Ok(_) => format!("Sent a test welcome to {name}."),
        Err(e) => format!(
            "I couldn't post in {name} ({}). Check that I can see it and send messages there.",
            e.code
        ),
    };
    let _ = ctx.reply_ephemeral(note);
}

/// The settings as `/welcome show` lists them.
fn describe(s: &Settings) -> String {
    let channel = s.channel_label();
    let dm =
        s.dm.as_deref()
            .map_or("off".to_owned(), |d| format!("\n> {d}"));
    format!(
        "**Welcome channel:** {channel}\n**Message:**\n> {}\n**Direct message:** {dm}\n\nIn messages, `{{member}}` mentions the new member and `{{name}}` is their name.",
        s.message()
    )
}
