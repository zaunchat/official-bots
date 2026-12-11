//! `/verify`: sets verification up and changes it. Offered to members who can manage roles
//! (`default_member_permissions`), since it hands out a role and changes who sees channels,
//! which they could do by hand; the owner can give it to another role in the bot's command
//! permissions. Every answer is shown only to whoever asked.

pub mod challenge;
pub mod kick;
pub mod limits;
pub mod lock;
pub mod log;
pub mod panel;
pub mod question;
pub mod raid;
pub mod setup;
pub mod status;
pub mod unlock;

use zaun_bot::prelude::*;
use zaun_bot::types::{OverrideTarget, PermissionOverride, Role};

use crate::settings;

pub const NAME: &str = "verify";

/// The `challenge`/`kind` option with its four choices.
fn kind_option(name: &str, what: &str) -> CreateCommandOption {
    CreateCommandOption::string(name, what)
        .choice("A button press", "button")
        .choice("A code in a picture", "captcha")
        .choice("Picking the named picture", "emoji")
        .choice("Answering your question", "question")
}

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Set up member verification")
        .needs(Permissions::MANAGE_ROLES)
        .sub_command(
            CreateSubCommand::new("setup", "Turn verification on: the role and the panel")
                .option(
                    CreateCommandOption::channel("channel", "Where the Verify panel goes")
                        .required()
                        .channel_types(["text", "announcement"]),
                )
                .option(CreateCommandOption::role(
                    "role",
                    "The role verified members get (I make one if empty)",
                ))
                .option(
                    CreateCommandOption::string(
                        "create-role",
                        "The name of the role I make (Verified if empty)",
                    )
                    .length(1, 32),
                )
                .option(kind_option(
                    "challenge",
                    "What Verify asks for (a button press if empty)",
                )),
        )
        .sub_command(
            CreateSubCommand::new("lock", "Keep a channel for verified members")
                .option(CreateCommandOption::channel("channel", "The channel").required()),
        )
        .sub_command(
            CreateSubCommand::new("unlock", "Open a locked channel to everyone again")
                .option(CreateCommandOption::channel("channel", "The channel").required()),
        )
        .sub_command(
            CreateSubCommand::new("challenge", "Change what Verify asks for")
                .option(kind_option("kind", "The challenge").required()),
        )
        .sub_command(
            CreateSubCommand::new("question", "Set the question and the answers accepted")
                .option(
                    CreateCommandOption::string("question", "What to ask")
                        .required()
                        .length(1, 200),
                )
                .option(
                    CreateCommandOption::string(
                        "answers",
                        "Accepted answers, separated by commas (capitals don't matter)",
                    )
                    .required()
                    .length(1, 300),
                ),
        )
        .sub_command(
            CreateSubCommand::new("limits", "Tries, cooldown and time to answer")
                .option(
                    CreateCommandOption::integer("attempts", "Tries before a cooldown (3)")
                        .range(1.0, 10.0),
                )
                .option(
                    CreateCommandOption::integer(
                        "cooldown",
                        "Cooldown after the tries, minutes (10)",
                    )
                    .range(1.0, 1440.0),
                )
                .option(
                    CreateCommandOption::integer("expires", "Minutes to answer a challenge (5)")
                        .range(1.0, 60.0),
                ),
        )
        .sub_command(
            CreateSubCommand::new("kick", "Kick members who don't verify in time").option(
                CreateCommandOption::integer("minutes", "Minutes after joining; 0 turns it off")
                    .required()
                    .range(0.0, 10080.0),
            ),
        )
        .sub_command(
            CreateSubCommand::new("log", "Where the staff log goes").option(
                CreateCommandOption::channel("channel", "The log channel (none if empty)")
                    .channel_types(["text", "announcement"]),
            ),
        )
        .sub_command(
            CreateSubCommand::new("raid", "When many joins at once count as a raid")
                .option(
                    CreateCommandOption::integer(
                        "joins",
                        "Joins that make a raid (10); 0 turns it off",
                    )
                    .required()
                    .range(0.0, 1000.0),
                )
                .option(
                    CreateCommandOption::integer("window", "Within how many seconds (60)")
                        .range(10.0, 3600.0),
                )
                .option(
                    CreateCommandOption::integer("duration", "Minutes raid mode lasts (30)")
                        .range(1.0, 1440.0),
                ),
        )
        .sub_command(CreateSubCommand::new(
            "status",
            "How verification is set up",
        ))
        .sub_command(
            CreateSubCommand::new("panel", "Post the Verify panel again").option(
                CreateCommandOption::channel("channel", "Where (the panel's channel if empty)")
                    .channel_types(["text", "announcement"]),
            ),
        )
}

/// Answers whoever asked, only to them.
fn tell(command: &CommandInteraction, text: impl Into<String>) -> Result {
    command.reply(CreateReply::from(text.into()).ephemeral(true))?;
    Ok(())
}

/// The community's roles and the position of the bot's highest one.
///
/// # Errors
/// The host's refusal to list roles.
fn roles_and_top(ctx: &Context, command: &CommandInteraction) -> Result<(Vec<Role>, u32)> {
    let roles = ctx.community().roles().fetch_all()?;
    let own = ctx
        .me()
        .and_then(|me| ctx.community().members().fetch(&me.member_id).ok())
        .map(|m| m.role_ids);
    let top = settings::bot_top(own.as_deref(), &command.context().bot_id, &roles);
    Ok((roles, top))
}

/// Whether two override targets are the same.
fn same(a: &OverrideTarget, b: &OverrideTarget) -> bool {
    match (a, b) {
        (OverrideTarget::Role(x), OverrideTarget::Role(y))
        | (OverrideTarget::Member(x), OverrideTarget::Member(y)) => x == y,
        _ => false,
    }
}

/// The override of `target` among `list`.
fn find<'a>(
    list: &'a [PermissionOverride],
    target: &OverrideTarget,
) -> Option<&'a PermissionOverride> {
    list.iter().find(|o| same(&o.target, target))
}

/// The bits a lock changes in a channel of `kind`: seeing it, and writing in one that holds
/// messages. Other kinds can't be locked.
fn lock_bits(kind: &str) -> Option<Permissions> {
    match kind {
        "text" | "announcement" => Some(Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES),
        "voice" | "category" => Some(Permissions::VIEW_CHANNEL),
        _ => None,
    }
}

/// The channel named by option `name`: its id and kind (fetched when the host didn't resolve it).
fn channel_of(
    ctx: &Context,
    command: &CommandInteraction,
    name: &str,
) -> Result<(Id, String, String)> {
    let id = command.option(name).id()?.to_owned();
    let (kind, label) = match command.option(name).channel() {
        Ok(c) => (c.kind.clone(), c.name.clone()),
        Err(_) => {
            let c = ctx.channel(id.clone()).fetch()?;
            (c.kind, c.name)
        }
    };
    Ok((id, kind, label))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::testing;

    use crate::challenge::Kind;
    use crate::events::member_joined;
    use crate::testkit::{Kit, Opt, command, ctx, member};

    fn staff() -> zaun_bot::types::Member {
        member("STAFF", &[])
    }

    #[test]
    fn settings_change_and_read_back() {
        let mut kit = Kit::ready(1, |_| {});
        let c = command(
            "question",
            &staff(),
            vec![
                Opt::Text("question", " What do we build here? "),
                Opt::Text("answers", "Bots, zaun bots"),
            ],
        );
        super::question::run(&mut kit.bot, &ctx(), &c).unwrap();
        let c = command("challenge", &staff(), vec![Opt::Text("kind", "question")]);
        super::challenge::run(&mut kit.bot, &ctx(), &c).unwrap();
        let c = command(
            "limits",
            &staff(),
            vec![Opt::Int("attempts", 5), Opt::Int("expires", 99)],
        );
        super::limits::run(&mut kit.bot, &ctx(), &c).unwrap();
        let s = kit.bot.db.settings();
        assert_eq!(s.question.as_deref(), Some("What do we build here?"));
        assert_eq!(s.answers, ["bots", "zaun bots"]);
        assert_eq!(s.challenge, Kind::Question);
        assert_eq!((s.attempts, s.cooldown_min, s.expires_min), (5, 10, 60));
        let _ = testing::calls();
        super::status::run(&mut kit.bot, &ctx(), &command("status", &staff(), vec![])).unwrap();
        let told = crate::testkit::answers(&testing::calls());
        assert!(
            told.contains("5 tries") && told.contains("2 accepted"),
            "{told}"
        );
    }

    #[test]
    fn turning_kicks_off_calls_off_the_waiting_ones() {
        let mut kit = Kit::ready(1, |_| {});
        let c = command("kick", &staff(), vec![Opt::Int("minutes", 30)]);
        super::kick::run(&mut kit.bot, &ctx(), &c).unwrap();
        assert_eq!(kit.bot.db.settings().kick_after_min, Some(30));
        member_joined::handle(&mut kit.bot, &ctx(), &member("M1", &[]));
        member_joined::handle(&mut kit.bot, &ctx(), &member("M2", &[]));
        assert_eq!(kit.armed().len(), 2);
        let c = command("kick", &staff(), vec![Opt::Int("minutes", 0)]);
        super::kick::run(&mut kit.bot, &ctx(), &c).unwrap();
        assert!(kit.armed().is_empty());
        assert_eq!(kit.bot.db.settings().kick_after_min, None);
    }

    #[test]
    fn raid_detection_is_tuned_or_turned_off() {
        let mut kit = Kit::ready(1_000, |_| {});
        let c = command(
            "raid",
            &staff(),
            vec![Opt::Int("joins", 5), Opt::Int("duration", 10)],
        );
        super::raid::run(&mut kit.bot, &ctx(), &c).unwrap();
        let rule = kit.bot.db.settings().raid.unwrap();
        assert_eq!((rule.joins, rule.window_s, rule.duration_s), (5, 60, 600));
        kit.bot
            .db
            .save_raid(crate::store::RaidState { until: 9_999 });
        let c = command("raid", &staff(), vec![Opt::Int("joins", 0)]);
        super::raid::run(&mut kit.bot, &ctx(), &c).unwrap();
        assert!(kit.bot.db.settings().raid.is_none());
        assert!(!kit.bot.raid_on());
    }
}
