//! `/voicerooms hub-add channel [category] [template] [limit]` makes a voice channel a hub
//! (or changes one); `/voicerooms hub-remove channel` stops it. Rooms already made stay until
//! they empty.

use zaun_bot::prelude::*;

use super::tell;
use crate::model::{Hub, MAX_HUBS};
use crate::{VoiceRooms, actions, setup};

const NOT_SAVED: &str =
    "I couldn't save that (my storage is full or not granted). Ask the community owner.";

pub fn add(bot: &mut VoiceRooms, ctx: &Context, command: &CommandInteraction) -> Result {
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
    // Check, not recite: what the bot holds in this hub and where its rooms go.
    let _ = command.defer_ephemeral();
    let Some(hub) = settings.hub(&channel).cloned() else {
        return Ok(());
    };
    let category = setup::category_of(ctx, &hub);
    let report = setup::check(ctx, &[hub], settings.notice.as_deref());
    let _ = command.edit_reply(crate::text::hub_added(
        &channel,
        category.as_deref(),
        &report,
        &settings,
    ));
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

    use zaun_bot::channel_admin::EVERYONE;
    use zaun_bot::types::PermissionOverride;

    use super::*;
    use crate::model::{BOT_ALLOW, Room};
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

    /// `/voicerooms hub-add channel:V category:CAT` with the host answering the check: the
    /// bot's community permissions, then in the hub, then in the category.
    fn add_hub(hub: Permissions) -> String {
        let memory = Memory::new();
        let (mut bot, _) = bot(&memory);
        let cmd = command(
            "hub-add",
            vec![id_option("channel", "V"), id_option("category", "CAT")],
            vec![
                channel("V", "voice", None),
                channel("CAT", "category", None),
            ],
        );
        perms(BOT_ALLOW);
        perms(hub);
        perms(BOT_ALLOW);
        add(&mut bot, &ctx(), &cmd).unwrap();
        let calls = testing::calls();
        let said = named(&calls, "interactions.edit_original");
        assert_eq!(said.len(), 1, "{calls:?}");
        said[0].args[1].clone()
    }

    /// Everything granted and the bot's role on top: the hub, and nothing it needs.
    #[test]
    fn a_hub_with_everything_says_so() {
        testing::reset();
        standing(9);
        let said = add_hub(BOT_ALLOW);
        assert!(said.contains("<#V> is a hub now: joining it"), "{said}");
        assert!(said.contains("in <#CAT>"), "{said}");
        assert!(!said.contains("I need"), "{said}");
        assert!(!said.contains("missing"), "{said}");
        assert!(!said.contains("move my role"), "{said}");
        // The owner is no surprise.
        assert!(said.contains("Nobody moves the community owner"), "{said}");
    }

    /// Move Members denied in the hub by an override for @everyone: exactly that, and where.
    #[test]
    fn a_permission_denied_by_an_override_is_named() {
        testing::reset();
        standing(9);
        testing::answer(
            "channels.overrides",
            Ok::<_, HostError>(vec![PermissionOverride::role(
                EVERYONE,
                0,
                Permissions::MOVE_MEMBERS.bits(),
            )]),
        );
        let said = add_hub(Permissions::VIEW_CHANNEL);
        assert!(said.contains("but I'm missing what it needs"), "{said}");
        assert!(
            said.contains("**Move Members** in <#V> (denied by an override for @everyone)"),
            "{said}"
        );
        assert!(
            !said.contains("Manage Channels"),
            "only what is missing: {said}"
        );
    }

    /// The bot's role below roles members hold: said, with what to do.
    #[test]
    fn a_role_too_low_is_said() {
        testing::reset();
        standing(2);
        // ADMINS is held by a person, MODS only by a bot.
        testing::answer(
            "community.members_with_role",
            Ok::<_, HostError>(vec![member("BOSS", None)]),
        );
        let mut other = member("OTHERBOT", None);
        other.bot_id = Some("X".into());
        testing::answer(
            "community.members_with_role",
            Ok::<_, HostError>(vec![other]),
        );
        let said = add_hub(BOT_ALLOW);
        assert!(said.contains("is a hub now: joining it"), "{said}");
        assert!(
            said.contains("at or above mine (**botrole**): members with **admins**."),
            "{said}"
        );
        assert!(!said.contains("**mods**"), "{said}");
        assert!(
            said.contains("move my role above theirs in Roles"),
            "{said}"
        );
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
