//! Welcome: greets each new member in a channel the owner picks, and optionally by direct
//! message. Set up with `/welcome` (members who can manage the community only): pick the
//! channel, write the message (`{member}` mentions them, `{name}` is their name), add a direct
//! message, preview it, or turn welcomes off. Bots are never welcomed.

pub mod settings;

use zaun_bot::prelude::*;
use zaun_bot::storage;
use zaun_bot::types::OptionKind;

use settings::Settings;

/// `MANAGE_COMMUNITY`: only members who can edit the community see `/welcome`.
const MANAGE_COMMUNITY: u64 = 1 << 3;
const KEY: &str = "settings";

#[derive(Default)]
struct Welcome {
    settings: Settings,
}

fn load() -> Settings {
    storage::get(KEY)
        .ok()
        .flatten()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// The channel welcome for `member`, filled in.
fn channel_welcome(s: &Settings, member_id: &str, name: &str) -> Reply {
    let (text, mentions) = settings::fill(s.message(), &mention::member(member_id), name);
    let reply = Reply::new().content(text);
    if mentions {
        reply.mention_member(member_id.to_owned())
    } else {
        reply
    }
}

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

impl Welcome {
    fn save(&mut self, s: Settings) -> Result<(), String> {
        let bytes = serde_json::to_vec(&s).map_err(|e| e.to_string())?;
        storage::set(KEY, &bytes).map_err(|e| e.code)?;
        self.settings = s;
        Ok(())
    }
}

impl Bot for Welcome {
    fn on_start(&mut self, _: &Config) {
        self.settings = load();
    }

    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        vec![
            SlashCommand::new("welcome", "Set up how new members are welcomed")
                .default_member_permissions(MANAGE_COMMUNITY)
                .sub_command(
                    SubCommand::new("channel", "Welcome new members in this channel").option(
                        CommandOptionBuilder::new(
                            OptionKind::Channel,
                            "channel",
                            "Where to post welcomes",
                        )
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
                .build(),
        ]
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        if command.name != "welcome" {
            return;
        }
        let sub = command.sub_command.clone().unwrap_or_default();
        let mut next = self.settings.clone();
        let done = match sub.as_str() {
            "channel" => match command.value("channel") {
                Some(zaun_bot::types::OptionValue::Id(id)) => {
                    // The host resolves the picked channel; its name is kept for messages to
                    // the owner (bots cannot look a channel up later).
                    next.channel_name = command
                        .resolved
                        .channels
                        .iter()
                        .find(|c| &c.channel_id == id)
                        .map(|c| c.name.clone());
                    next.channel = Some(id.clone());
                    format!("New members will be welcomed in {}.", next.channel_label())
                }
                _ => "Pick a channel.".to_owned(),
            },
            "message" => match settings::check_message(command.str("text").unwrap_or("")) {
                Ok(text) => {
                    next.message = Some(text);
                    "The welcome message is saved. Try it with /welcome test.".to_owned()
                }
                Err(why) => {
                    let _ = ctx.reply_ephemeral(format!("I can't use that message: {why}."));
                    return;
                }
            },
            "dm" => match command.str("text").map(settings::check_message) {
                Some(Ok(text)) => {
                    next.dm = Some(text);
                    "New members will also get this direct message (unless they turned off messages from bots).".to_owned()
                }
                Some(Err(why)) => {
                    let _ = ctx.reply_ephemeral(format!("I can't use that message: {why}."));
                    return;
                }
                None => {
                    next.dm = None;
                    "New members won't get a direct message.".to_owned()
                }
            },
            "show" => {
                let _ = ctx.reply_ephemeral(describe(&self.settings));
                return;
            }
            "test" => {
                let me = &ctx.member;
                let Some(channel) = self.settings.channel.clone() else {
                    let _ =
                        ctx.reply_ephemeral("Pick a welcome channel first with /welcome channel.");
                    return;
                };
                let sent = zaun_bot::messages::send(
                    &channel,
                    &channel_welcome(&self.settings, &me.member_id, &me.display_name).build(),
                    None,
                );
                let name = self.settings.channel_label();
                let note = match sent {
                    Ok(_) => format!("Sent a test welcome to {name}."),
                    Err(e) => format!(
                        "I couldn't post in {name} ({}). Check that I can see it and send messages there.",
                        e.code
                    ),
                };
                let _ = ctx.reply_ephemeral(note);
                return;
            }
            "off" => {
                next = Settings {
                    message: next.message,
                    ..Settings::default()
                };
                "Welcomes are off. Your message is kept for when you pick a channel again."
                    .to_owned()
            }
            _ => return,
        };
        match self.save(next) {
            Ok(()) => {
                let _ = ctx.reply_ephemeral(done);
            }
            Err(code) => {
                log_info!("settings not saved: {code}");
                let _ = ctx
                    .reply_ephemeral("I couldn't save that (my storage is not granted or full).");
            }
        }
    }

    fn on_member_join(&mut self, ctx: EventContext, member: Member) {
        if member.is_bot() || !self.settings.active() {
            return;
        }
        if let Some(channel) = self.settings.channel.as_deref()
            && let Err(e) = ctx.send(
                channel,
                channel_welcome(&self.settings, &member.member_id, &member.display_name),
            )
        {
            log_info!("no channel welcome for {}: {}", member.member_id, e.code);
        }
        if let Some(dm) = self.settings.dm.as_deref() {
            let (text, _) = settings::fill(dm, &member.display_name, &member.display_name);
            // A member who turned off messages from bots is left alone.
            if let Err(e) = member.send(text) {
                log_info!("no welcome DM for {}: {}", member.member_id, e.code);
            }
        }
    }
}

export_bot!(Welcome);
