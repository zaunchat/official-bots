//! The room panel (`/room panel`). Each file handles one kind of component, named by what its
//! `custom_id` starts with: `p:` the buttons, `pi:`/`pk:`/`pt:` the member pickers, `rn:`/`lm:`
//! the rename and limit forms. The rest of each id is what to do and the room's channel id.
//! Only the room's owner gets anywhere with them.

pub mod forms;
pub mod panel;
pub mod pick;

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::kv::Memory;
    use zaun_bot::testing;
    use zaun_bot::types::{ComponentData, ModalData, ModalValue, Resolved};
    use zaun_bot::{ComponentInteraction, ModalInteraction};

    use crate::model::Room;
    use crate::testkit::*;

    fn resolved() -> Resolved {
        Resolved {
            members: vec![],
            roles: vec![],
            channels: vec![],
            messages: vec![],
            attachments: vec![],
        }
    }

    fn click(by: &str, custom_id: &str, values: &[&str]) -> ComponentInteraction {
        ComponentInteraction::new(
            interaction(by, Some("R1")),
            ComponentData {
                custom_id: custom_id.into(),
                component_type: if values.is_empty() { 2 } else { 5 },
                values: values.iter().map(|v| (*v).to_owned()).collect(),
                resolved: resolved(),
            },
        )
    }

    fn submit(by: &str, custom_id: &str, field: &str, value: &str) -> ModalInteraction {
        ModalInteraction::new(
            interaction(by, Some("R1")),
            ModalData {
                custom_id: custom_id.into(),
                components: vec![ModalValue {
                    id: None,
                    custom_id: field.into(),
                    component_type: 4,
                    value: Some(value.into()),
                    values: vec![],
                }],
                resolved: resolved(),
            },
        )
    }

    fn bot_with_room() -> crate::VoiceRooms {
        let memory = Memory::new();
        let (mut bot, _) = with_hub(&memory, None);
        let mut room = Room::new("R1", "SAM", HUB, 0);
        room.join("SAM");
        room.join("ANA");
        bot.save(room);
        bot
    }

    fn args(id: &str) -> zaun_bot::custom_id::Args<'_> {
        zaun_bot::custom_id::split(id).1
    }

    #[test]
    fn the_panel_shows_the_room_and_its_controls() {
        let mut room = Room::new("R1", "SAM", HUB, 0);
        room.limit = Some(4);
        room.locked = true;
        let body = format!("{:?}", super::panel::render(&room, Some("Done.")).build());
        assert!(body.contains("p:unlock:R1"), "a locked room offers Unlock");
        assert!(body.contains("p:hide:R1"));
        assert!(body.contains("pi:R1") && body.contains("pk:R1") && body.contains("pt:R1"));
        assert!(body.contains("rn:R1") || body.contains("p:rename:R1"));
        assert!(body.contains("Done."));
        assert!(body.contains("4"));
    }

    #[test]
    fn buttons_act_for_the_owner_only() {
        testing::reset();
        let mut bot = bot_with_room();
        let ctx = ctx();
        let id = "p:lock:R1";
        super::panel::run(&mut bot, &ctx, &click("ANA", id, &[]), args(id)).unwrap_err();
        assert!(!bot.room("R1").unwrap().locked);
        super::panel::run(&mut bot, &ctx, &click("SAM", id, &[]), args(id)).unwrap();
        assert!(bot.room("R1").unwrap().locked);
        let calls = testing::calls();
        let answer = named(&calls, "interactions.respond");
        assert!(
            answer.last().unwrap().args[1].contains("UpdateMessage"),
            "the panel updates"
        );
        assert!(answer.last().unwrap().args[1].contains("p:unlock:R1"));
        // Rename opens a form.
        let id = "p:rename:R1";
        super::panel::run(&mut bot, &ctx, &click("SAM", id, &[]), args(id)).unwrap();
        let calls = testing::calls();
        assert!(named(&calls, "interactions.respond")[0].args[1].contains("Modal"));
    }

    #[test]
    fn pickers_invite_kick_and_hand_over() {
        testing::reset();
        let mut bot = bot_with_room();
        let ctx = ctx();
        let id = "pi:R1";
        super::pick::invite(&mut bot, &ctx, &click("SAM", id, &["BO"]), args(id)).unwrap();
        assert_eq!(bot.room("R1").unwrap().invited, ["BO"]);
        let id = "pt:R1";
        super::pick::transfer(&mut bot, &ctx, &click("SAM", id, &["ANA"]), args(id)).unwrap();
        assert_eq!(bot.room("R1").unwrap().owner, "ANA");
        let id = "pk:R1";
        super::pick::kick(&mut bot, &ctx, &click("SAM", id, &["BO"]), args(id)).unwrap_err();
        assert!(
            bot.room("R1").unwrap().kicked.is_empty(),
            "SAM no longer owns it"
        );
    }

    #[test]
    fn forms_rename_and_set_the_limit() {
        testing::reset();
        let mut bot = bot_with_room();
        let ctx = ctx();
        testing::answer(
            "channels.edit",
            Ok::<_, zaun_bot::types::HostError>(channel("R1", "voice", None)),
        );
        let id = "rn:R1";
        super::forms::rename(
            &mut bot,
            &ctx,
            &submit("SAM", id, "name", "Study"),
            args(id),
        )
        .unwrap();
        assert!(named(&testing::calls(), "channels.edit")[0].args[1].contains("Study"));
        let id = "lm:R1";
        super::forms::limit(&mut bot, &ctx, &submit("SAM", id, "limit", "3"), args(id)).unwrap();
        assert_eq!(bot.room("R1").unwrap().limit, Some(3));
        let err = super::forms::limit(
            &mut bot,
            &ctx,
            &submit("SAM", id, "limit", "lots"),
            args(id),
        )
        .unwrap_err();
        assert!(err.message().contains("number"));
    }
}
