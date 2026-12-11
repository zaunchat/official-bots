//! `/voicerooms hub-add channel [category] [template] [limit]` makes a voice channel a hub
//! (or changes one); `/voicerooms hub-remove channel` stops it. Rooms already made stay until
//! they empty.

use zaun_bot::prelude::*;

use super::tell;
use crate::model::{Hub, MAX_HUBS};
use crate::{VoiceRooms, actions};

const NOT_SAVED: &str =
    "I couldn't save that (my storage is full or not granted). Ask the community owner.";

pub fn add(bot: &mut VoiceRooms, _: &Context, command: &CommandInteraction) -> Result {
    let channel = command.option("channel").id()?.to_owned();
    if let Ok(c) = command.option("channel").channel()
        && c.kind != "voice"
    {
        return Err(format!("#{} isn't a voice channel.", c.name).into());
    }
    if bot.room(&channel).is_some() {
        return Err("That's a member's room: pick another voice channel.".into());
    }
    let category = command.option("category").id().ok().map(str::to_owned);
    if let Ok(c) = command.option("category").channel()
        && c.kind != "category"
    {
        return Err(format!("#{} isn't a category.", c.name).into());
    }
    let template = command
        .option("template")
        .string()
        .ok()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned);
    let limit = actions::limit_of(command.get::<i64>("limit"));
    let mut settings = bot.db.settings();
    let hub = Hub {
        channel: channel.clone(),
        category,
        template,
        limit,
    };
    let full = settings.hubs.len() >= MAX_HUBS;
    match settings.hubs.iter_mut().find(|h| h.channel == channel) {
        Some(h) => *h = hub,
        None if full => {
            return Err(
                format!("You have {MAX_HUBS} hubs already, the most. Remove one first.").into(),
            );
        }
        None => settings.hubs.push(hub),
    }
    bot.db.save_settings(&settings).map_err(|_| NOT_SAVED)?;
    tell(command, crate::text::hub_added(&channel));
    Ok(())
}

pub fn remove(bot: &mut VoiceRooms, _: &Context, command: &CommandInteraction) -> Result {
    let channel = command.option("channel").id()?.to_owned();
    let mut settings = bot.db.settings();
    let before = settings.hubs.len();
    settings.hubs.retain(|h| h.channel != channel);
    if settings.hubs.len() == before {
        return Err("That channel isn't a hub.".into());
    }
    bot.db.save_settings(&settings).map_err(|_| NOT_SAVED)?;
    tell(
        command,
        format!(
            "{} no longer makes rooms. Rooms already made stay until they empty.",
            zaun_bot::mention::channel(&channel)
        ),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::kv::Memory;
    use zaun_bot::testing;
    use zaun_bot::types::{
        CommandData, CommandKind, OptionKind, OptionValue, ReceivedOption, Resolved,
    };

    use super::*;
    use crate::model::Room;
    use crate::testkit::*;

    fn command(
        sub: &str,
        options: Vec<ReceivedOption>,
        channels: Vec<Channel>,
    ) -> CommandInteraction {
        CommandInteraction::new(
            interaction("STAFF", None),
            CommandData {
                command_id: "C".into(),
                name: "voicerooms".into(),
                kind: CommandKind::ChatInput,
                group: None,
                sub_command: Some(sub.into()),
                options,
                resolved: Resolved {
                    members: vec![],
                    roles: vec![],
                    channels,
                    messages: vec![],
                    attachments: vec![],
                },
                target_id: None,
            },
        )
    }

    fn id_option(name: &str, id: &str) -> ReceivedOption {
        ReceivedOption {
            name: name.into(),
            kind: OptionKind::Channel,
            value: OptionValue::Id(id.into()),
            focused: false,
        }
    }

    #[test]
    fn hubs_are_voice_channels_and_not_rooms() {
        testing::reset();
        let memory = Memory::new();
        let (mut bot, _) = bot(&memory);
        let text = command(
            "hub-add",
            vec![id_option("channel", "T")],
            vec![channel("T", "text", None)],
        );
        assert!(add(&mut bot, &ctx(), &text).is_err());
        bot.save(Room::new("R1", "SAM", "H", 0));
        let room = command(
            "hub-add",
            vec![id_option("channel", "R1")],
            vec![channel("R1", "voice", None)],
        );
        assert!(add(&mut bot, &ctx(), &room).is_err());
        let ok = command(
            "hub-add",
            vec![id_option("channel", "V"), id_option("category", "CAT")],
            vec![
                channel("V", "voice", None),
                channel("CAT", "category", None),
            ],
        );
        add(&mut bot, &ctx(), &ok).unwrap();
        add(&mut bot, &ctx(), &ok).unwrap();
        let hubs = bot.db.settings().hubs;
        assert_eq!(hubs.len(), 1, "adding again changes the hub");
        assert_eq!(hubs[0].category.as_deref(), Some("CAT"));
        let gone = command("hub-remove", vec![id_option("channel", "V")], vec![]);
        remove(&mut bot, &ctx(), &gone).unwrap();
        assert!(bot.db.settings().hubs.is_empty());
        assert!(remove(&mut bot, &ctx(), &gone).is_err());
    }
}
