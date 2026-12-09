//! `/mod-settings`: the owner sets the bot up: the mod-log channel, escalation of warnings to
//! a timeout, direct messages to members, and whether edits and deletions are logged. Offered
//! to the owner only, so whoever uses it is the owner: the bot remembers them, to keep their
//! messages out of `/purge` and to check rank the way the host does.

use zaun_bot::prelude::*;
use zaun_bot::types::{OptionKind, OptionValue};

use super::OWNER_ONLY;
use crate::modlog::{self, GRAY, entry};
use crate::settings::Settings;
use crate::{Moderation, duration, store};

pub const NAME: &str = "mod-settings";

pub fn definition() -> ApplicationCommand {
    let on_off = || CommandOptionBuilder::new(OptionKind::Boolean, "on", "On or off").required();
    SlashCommand::new(NAME, "Set up the moderation bot (owner only)")
        .default_member_permissions(OWNER_ONLY)
        .sub_command(
            SubCommand::new("log-channel", "Keep the mod log in this channel").option(
                CommandOptionBuilder::new(OptionKind::Channel, "channel", "The mod-log channel")
                    .required(),
            ),
        )
        .sub_command(SubCommand::new("log-off", "Stop the mod log"))
        .sub_command(
            SubCommand::new("escalation", "Time members out after a number of warnings")
                .option(
                    CommandOptionBuilder::integer("warnings", "Every this many warnings (0: off)")
                        .required()
                        .range(0.0, 20.0),
                )
                .option(
                    CommandOptionBuilder::string("timeout", "For how long, like 1h (1h if empty)")
                        .length(1, 40),
                ),
        )
        .sub_command(
            SubCommand::new(
                "notify",
                "Tell members by direct message when they are warned, timed out, kicked or banned",
            )
            .option(on_off()),
        )
        .sub_command(
            SubCommand::new(
                "log-edits",
                "Log edited messages, with the text before and after",
            )
            .option(on_off()),
        )
        .sub_command(
            SubCommand::new(
                "log-deletes",
                "Log deleted messages (who and where, never the text)",
            )
            .option(on_off()),
        )
        .sub_command(SubCommand::new("show", "Show the settings"))
        .build()
}

pub fn run(bot: &mut Moderation, ctx: &Context, command: &CommandData) {
    // Only the owner can use this command, so whoever does is the owner.
    let mut next = bot.settings.clone();
    next.owner = Some(ctx.member.member_id.clone());
    let sub = command.sub_command.as_deref().unwrap_or_default();
    let answer = match sub {
        "log-channel" => {
            let Some(OptionValue::Id(id)) = command.value("channel") else {
                let _ = ctx.reply_ephemeral("Pick a channel.");
                return;
            };
            next.log_channel_name = command
                .resolved
                .channels
                .iter()
                .find(|c| &c.channel_id == id)
                .map(|c| c.name.clone());
            next.log_channel = Some(id.clone());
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
            let at = command.int("warnings").unwrap_or(0);
            let Ok(at) = u32::try_from(at) else {
                let _ = ctx.reply_ephemeral("Pick 0 (off) to 20 warnings.");
                return;
            };
            if at > 20 {
                let _ = ctx.reply_ephemeral("Pick 0 (off) to 20 warnings.");
                return;
            }
            if let Some(text) = command.str("timeout") {
                match duration::parse(text) {
                    Ok(s) => next.escalate_secs = s,
                    Err(why) => {
                        let _ = ctx.reply_ephemeral(format!("How long a timeout? {why}."));
                        return;
                    }
                }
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
            next.notify = command.bool("on").unwrap_or(true);
            if next.notify {
                "Members are told by direct message when they are warned, timed out, kicked \
                 or banned (unless they turned off messages from bots)."
                    .to_owned()
            } else {
                "Members are no longer told by direct message.".to_owned()
            }
        }
        "log-edits" => {
            next.log_edits = command.bool("on").unwrap_or(true);
            format!(
                "Edits are {}logged.",
                if next.log_edits { "" } else { "no longer " }
            )
        }
        "log-deletes" => {
            next.log_deletes = command.bool("on").unwrap_or(true);
            format!(
                "Deletions are {}logged.",
                if next.log_deletes { "" } else { "no longer " }
            )
        }
        "show" => describe(&next),
        _ => return,
    };
    let first_log = sub == "log-channel";
    match store::save(store::SETTINGS, &next) {
        Ok(()) => bot.settings = next,
        Err(code) => {
            log_info!("settings not saved: {code}");
            let _ =
                ctx.reply_ephemeral("I couldn't save that (my storage is full or not granted).");
            return;
        }
    }
    let _ = ctx.reply_ephemeral(answer);
    if first_log
        && modlog::post(
            bot,
            entry(
                "Mod log",
                GRAY,
                &[("Started by", mention::member(&ctx.member.member_id))],
            ),
        )
        .is_none()
    {
        let _ = ctx.followup(
            Reply::new()
                .content(format!(
                    "I couldn't post in {}: check that I can see it, send messages and embed \
                     links there.",
                    bot.settings.log_label()
                ))
                .ephemeral(),
        );
    }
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
