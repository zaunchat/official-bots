//! `/welcome`: sets up how new members are welcomed. Picks the welcome channel, writes the
//! channel message and the optional direct message, shows the settings, sends a test welcome,
//! or turns welcomes off. Offered to members who can manage the community
//! (`default_member_permissions`); every answer is shown only to whoever asked. Each
//! sub-command has its own handler (routed in `mod.rs`).

use zaun_bot::prelude::*;

use crate::Welcome;
use crate::settings::{self, Settings};

pub const NAME: &str = "welcome";

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Set up how new members are welcomed")
        // Only members who can edit the community see `/welcome`.
        .needs(Permissions::MANAGE_COMMUNITY)
        .sub_command(
            CreateSubCommand::new("channel", "Welcome new members in this channel").option(
                CreateCommandOption::channel("channel", "Where to post welcomes").required(),
            ),
        )
        .sub_command(
            CreateSubCommand::new(
                "message",
                "Write the welcome message ({member} mentions them, {name} is their name)",
            )
            .option(
                CreateCommandOption::string("text", "The message")
                    .required()
                    .length(1, 1500),
            ),
        )
        .sub_command(
            CreateSubCommand::new(
                "dm",
                "Also send new members a direct message (leave empty to stop)",
            )
            .option(CreateCommandOption::string("text", "The direct message").length(1, 1500)),
        )
        .sub_command(CreateSubCommand::new("show", "Show the settings"))
        .sub_command(CreateSubCommand::new(
            "test",
            "Welcome yourself, to see how it looks",
        ))
        .sub_command(CreateSubCommand::new("off", "Stop welcoming new members"))
}

/// The sub-commands that change the settings work on a copy, `next`, which is stored and
/// then used; the owner's answer says what changed.
fn apply(bot: &mut Welcome, cmd: &CommandInteraction, next: Settings, answer: String) -> Result {
    match bot.save(next) {
        Ok(()) => {
            let _ = cmd.reply(CreateReply::from(answer).ephemeral(true));
        }
        Err(code) => {
            log_info!("settings not saved: {code}");
            let _ = cmd.reply(
                CreateReply::from("I couldn't save that (my storage is not granted or full).")
                    .ephemeral(true),
            );
        }
    }
    Ok(())
}

pub fn channel(bot: &mut Welcome, _: &Context, cmd: &CommandInteraction) -> Result {
    let mut next = bot.settings.clone();
    let answer = match cmd.option("channel").id() {
        Err(_) => "Pick a channel.".to_owned(),
        Ok(id) => {
            // The host resolves the picked channel; its name is kept for messages to the
            // owner (bots cannot look a channel up later).
            next.channel_name = cmd.option("channel").channel().ok().map(|c| c.name.clone());
            next.channel = Some(id.to_owned());
            format!("New members will be welcomed in {}.", next.channel_label())
        }
    };
    apply(bot, cmd, next, answer)
}

pub fn message(bot: &mut Welcome, _: &Context, cmd: &CommandInteraction) -> Result {
    let mut next = bot.settings.clone();
    next.message = Some(check(cmd.option("text").string().unwrap_or(""))?);
    let answer = "The welcome message is saved. Try it with /welcome test.".to_owned();
    apply(bot, cmd, next, answer)
}

pub fn dm(bot: &mut Welcome, _: &Context, cmd: &CommandInteraction) -> Result {
    let mut next = bot.settings.clone();
    let answer = if let Ok(text) = cmd.option("text").string() {
        next.dm = Some(check(text)?);
        "New members will also get this direct message (unless they turned off messages from \
         bots)."
    } else {
        next.dm = None;
        "New members won't get a direct message."
    };
    apply(bot, cmd, next, answer.to_owned())
}

/// A message the owner typed, checked; the refusal is their answer.
fn check(text: &str) -> Result<String, String> {
    settings::check_message(text).map_err(|why| format!("I can't use that message: {why}."))
}

pub fn show(bot: &mut Welcome, _: &Context, cmd: &CommandInteraction) -> Result {
    let _ = cmd.reply(CreateReply::from(describe(&bot.settings)).ephemeral(true));
    Ok(())
}

/// Turns welcomes off, keeping the channel message for later.
pub fn off(bot: &mut Welcome, _: &Context, cmd: &CommandInteraction) -> Result {
    let next = Settings {
        message: bot.settings.message.clone(),
        ..Settings::default()
    };
    let answer =
        "Welcomes are off. Your message is kept for when you pick a channel again.".to_owned();
    apply(bot, cmd, next, answer)
}

/// Welcomes whoever asked in the welcome channel, so the owner sees how it looks.
pub fn test(bot: &mut Welcome, ctx: &Context, cmd: &CommandInteraction) -> Result {
    let me = cmd.member();
    let channel = bot.settings.channel.as_deref();
    let channel = channel.ok_or("Pick a welcome channel first with /welcome channel.")?;
    let sent = ctx.send(
        channel,
        bot.channel_welcome(&me.member_id, &me.display_name),
    );
    let name = bot.settings.channel_label();
    let note = match sent {
        Ok(_) => format!("Sent a test welcome to {name}."),
        Err(e) => format!(
            "I couldn't post in {name} ({}). Check that I can see it and send messages there.",
            e.code
        ),
    };
    let _ = cmd.reply(CreateReply::from(note).ephemeral(true));
    Ok(())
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
