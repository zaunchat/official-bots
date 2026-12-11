//! `/mod-settings`: the owner sets the bot up: the mod-log channel, escalation of warnings to
//! a timeout, direct messages to members, and whether edits and deletions are logged. Offered
//! to the owner only, so whoever uses it is the owner: the bot remembers them, to keep their
//! messages out of `/purge` and to check rank the way the host does.

use zaun_bot::prelude::*;

use super::{not_saved, tell};
use crate::modlog::{self, GRAY, entry};
use crate::settings::Settings;
use crate::{Moderation, duration, store};

pub const NAME: &str = "mod-settings";

pub fn definition() -> CreateCommand {
    let on_off = || CreateCommandOption::boolean("on", "On or off").required();
    CreateCommand::new(NAME, "Set up the moderation bot (owner only)")
        .owner_only()
        .sub_command(
            CreateSubCommand::new("log-channel", "Keep the mod log in this channel")
                .option(CreateCommandOption::channel("channel", "The mod-log channel").required()),
        )
        .sub_command(CreateSubCommand::new("log-off", "Stop the mod log"))
        .sub_command(
            CreateSubCommand::new("escalation", "Time members out after a number of warnings")
                .option(
                    CreateCommandOption::integer("warnings", "Every this many warnings (0: off)")
                        .required()
                        .range(0.0, 20.0),
                )
                .option(
                    CreateCommandOption::string("timeout", "For how long, like 1h (1h if empty)")
                        .length(1, 40),
                ),
        )
        .sub_command(
            CreateSubCommand::new(
                "notify",
                "Tell members by direct message when they are warned, timed out, kicked or banned",
            )
            .option(on_off()),
        )
        .sub_command(
            CreateSubCommand::new(
                "log-edits",
                "Log edited messages, with the text before and after",
            )
            .option(on_off()),
        )
        .sub_command(
            CreateSubCommand::new(
                "log-deletes",
                "Log deleted messages (who and where, never the text)",
            )
            .option(on_off()),
        )
        .sub_command(CreateSubCommand::new("show", "Show the settings"))
}

pub fn run(bot: &mut Moderation, _: &Context, command: &CommandInteraction) -> Result {
    // Only the owner can use this command, so whoever does is the owner.
    let mut next = bot.settings.clone();
    next.owner = Some(command.member().member_id.clone());
    let sub = command.sub_command().unwrap_or_default();
    let answer = match sub {
        "log-channel" => {
            let id = command
                .option("channel")
                .id()
                .ok()
                .ok_or("Pick a channel.")?;
            next.log_channel_name = command
                .option("channel")
                .channel()
                .ok()
                .map(|c| c.name.clone());
            next.log_channel = Some(id.to_owned());
            format!(
                "The mod log goes to {}. Make sure only moderators can see it.",
                next.log_label()
            )
        }
        "log-off" => {
            next.log_channel = None;
            next.log_channel_name = None;
            "The mod log is off.".to_owned()
        }
        "escalation" => {
            let at = command.option("warnings").integer().unwrap_or(0);
            let at = u32::try_from(at)
                .ok()
                .filter(|at| *at <= 20)
                .ok_or("Pick 0 (off) to 20 warnings.")?;
            if let Ok(text) = command.option("timeout").string() {
                next.escalate_secs =
                    duration::parse(text).map_err(|why| format!("How long a timeout? {why}."))?;
            }
            next.escalate_at = at;
            if at == 0 {
                "Warnings no longer lead to a timeout.".to_owned()
            } else {
                format!(
                    "Every {at} warnings, the member is timed out for {}.",
                    duration::say(next.escalate_secs)
                )
            }
        }
        "notify" => {
            next.notify = command.option("on").boolean().unwrap_or(true);
            if next.notify {
                "Members are told by direct message when they are warned, timed out, kicked \
                 or banned (unless they turned off messages from bots)."
                    .to_owned()
            } else {
                "Members are no longer told by direct message.".to_owned()
            }
        }
        "log-edits" => {
            next.log_edits = command.option("on").boolean().unwrap_or(true);
            format!(
                "Edits are {}logged.",
                if next.log_edits { "" } else { "no longer " }
            )
        }
        "log-deletes" => {
            next.log_deletes = command.option("on").boolean().unwrap_or(true);
            format!(
                "Deletions are {}logged.",
                if next.log_deletes { "" } else { "no longer " }
            )
        }
        "show" => describe(&next),
        _ => return Ok(()),
    };
    let first_log = sub == "log-channel";
    store::save(store::SETTINGS, &next).map_err(|code| {
        not_saved(
            "settings",
            &code,
            "I couldn't save that (my storage is full or not granted).",
        )
    })?;
    bot.settings = next;
    let _ = tell(command, answer);
    if first_log
        && modlog::post(
            bot,
            entry(
                "Mod log",
                GRAY,
                &[("Started by", mention::member(&command.member().member_id))],
            ),
        )
        .is_none()
    {
        let _ = command.follow_up(
            CreateReply::new()
                .content(format!(
                    "I couldn't post in {}: check that I can see it, send messages and embed \
                     links there.",
                    bot.settings.log_label()
                ))
                .ephemeral(true),
        );
    }
    Ok(())
}

/// The answer to `/mod-settings show`.
fn describe(s: &Settings) -> String {
    let on = |b: bool| if b { "on" } else { "off" };
    let escalation = if s.escalate_at == 0 {
        "off".to_owned()
    } else {
        format!(
            "every {} warnings, a timeout of {}",
            s.escalate_at,
            duration::say(s.escalate_secs)
        )
    };
    format!(
        "**Mod log:** {}\n**Escalation:** {escalation}\n**Tell members by direct message:** {}\n\
         **Log edits:** {}\n**Log deletions:** {}",
        s.log_label(),
        on(s.notify),
        on(s.log_edits),
        on(s.log_deletes),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_back() {
        let s = Settings {
            escalate_at: 3,
            ..Settings::default()
        };
        let text = describe(&s);
        assert!(text.contains("**Mod log:** off"));
        assert!(text.contains("every 3 warnings, a timeout of 1 hour"));
        assert!(text.contains("**Log edits:** on"));
    }
}
