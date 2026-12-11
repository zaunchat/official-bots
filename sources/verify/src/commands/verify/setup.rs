//! `/verify setup channel [role] [create-role] [challenge]`: turns verification on. The role is
//! the one picked (refused when anyone could abuse it, a bot owns it, or it is at or above my
//! own) or one I make without any permissions; the panel goes to `channel`; the answer says
//! how to keep channels for verified members.

use zaun_bot::prelude::*;
use zaun_bot::raw::roles::NewRole;

use crate::challenge::Kind;
use crate::{Verify, settings, staff_log, text};

pub fn run(bot: &mut Verify, ctx: &Context, command: &CommandInteraction) -> Result {
    let (channel, kind, name) = super::channel_of(ctx, command, "channel")?;
    if !["text", "announcement"].contains(&kind.as_str()) {
        return Err(format!("I can't post the panel in #{name}: pick a text channel.").into());
    }
    let mut s = bot.db.settings();
    let (role, created) = match command.option("role").role() {
        Ok(picked) => {
            let (roles, top) = super::roles_and_top(ctx, command)?;
            let current = roles
                .iter()
                .find(|r| r.role_id == picked.role_id)
                .unwrap_or(picked);
            settings::check_role(current, top)?;
            (picked.role_id.clone(), false)
        }
        Err(_) => {
            let name = command
                .get::<String>("create-role")
                .unwrap_or_else(|| "Verified".to_owned());
            let made = ctx
                .community()
                .roles()
                .create(&NewRole::named(name).color(staff_log::GOOD))
                .map_err(|e| {
                    format!(
                        "I couldn't make the role ({}): I need Manage Roles. Or pick a role.",
                        e.code
                    )
                })?;
            (made.role_id, true)
        }
    };
    if let Some(k) = command
        .get::<String>("challenge")
        .as_deref()
        .and_then(Kind::parse)
    {
        s.challenge = k;
    }
    s.role = Some(role.clone());
    if s.channel.as_deref() != Some(channel.as_str()) {
        super::panel::remove(ctx, &s);
        s.panel = None;
    }
    s.channel = Some(channel.clone());
    super::panel::post(ctx, &mut s)?;
    bot.db.save_settings(&s).map_err(|e| {
        ctx.log().info(format!("settings not saved: {}", e.code));
        "I couldn't save the settings (my storage is full or not granted)."
    })?;
    super::tell(command, text::set_up(&role, &channel, created, &s))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::Permissions as P;
    use zaun_bot::testing;
    use zaun_bot::types::HostError;

    use super::*;
    use crate::testkit::{BOT_MEMBER, Kit, Opt, channel, command, ctx, member, named, role};

    const T0: u64 = 3_000_000_000;

    fn staff() -> Member {
        member("STAFF", &[])
    }

    /// The bot's member holds BOTROLE at position 5.
    fn roles(extra: Role) -> Vec<Role> {
        testing::answer(
            "community.list_roles",
            Ok::<Vec<Role>, HostError>(vec![role("BOTROLE", 5, P::NONE), extra.clone()]),
        );
        let mut me = member(BOT_MEMBER, &["BOTROLE"]);
        me.bot_id = Some("BOT".to_owned());
        testing::answer("community.get_member", Ok::<Member, HostError>(me));
        vec![extra]
    }

    #[test]
    fn setup_makes_the_role_and_posts_the_panel() {
        let mut kit = Kit::new(T0);
        testing::answer(
            "roles.create",
            Ok::<Role, HostError>(role("NEWROLE", 1, P::NONE)),
        );
        testing::answer(
            "messages.send",
            Ok::<String, HostError>("PANELMSG".to_owned()),
        );
        let c = command(
            "setup",
            &staff(),
            vec![
                Opt::Channel("channel", channel("WELCOME", "text")),
                Opt::Text("challenge", "captcha"),
            ],
        );
        run(&mut kit.bot, &ctx(), &c).unwrap();
        let calls = testing::calls();
        let made = named(&calls, "roles.create");
        assert!(made[0].args[0].contains("\"Verified\""));
        assert!(
            made[0].args[0].contains("permissions: 0"),
            "{}",
            made[0].args[0]
        );
        let panel = named(&calls, "messages.send");
        assert_eq!(panel[0].args[0], "\"WELCOME\"");
        assert!(panel[0].args[1].contains("Another kind of challenge"));
        let s = kit.bot.db.settings();
        assert_eq!(s.role.as_deref(), Some("NEWROLE"));
        assert_eq!(s.channel.as_deref(), Some("WELCOME"));
        assert_eq!(s.panel.as_deref(), Some("PANELMSG"));
        assert_eq!(s.challenge, Kind::Captcha);
        let told = crate::testkit::answers(&calls);
        assert!(told.contains("/verify lock"), "{told}");
    }

    #[test]
    fn setup_takes_a_plain_role_below_mine() {
        let mut kit = Kit::new(T0);
        let picked = roles(role("MEMBERS", 2, P::VIEW_CHANNEL | P::SEND_MESSAGES)).remove(0);
        let c = command(
            "setup",
            &staff(),
            vec![
                Opt::Channel("channel", channel("WELCOME", "text")),
                Opt::Role("role", picked),
            ],
        );
        run(&mut kit.bot, &ctx(), &c).unwrap();
        assert!(named(&testing::calls(), "roles.create").is_empty());
        assert_eq!(kit.bot.db.settings().role.as_deref(), Some("MEMBERS"));
    }

    fn refused_role(r: Role) -> String {
        let mut kit = Kit::new(T0);
        let picked = roles(r).remove(0);
        let c = command(
            "setup",
            &staff(),
            vec![
                Opt::Channel("channel", channel("WELCOME", "text")),
                Opt::Role("role", picked),
            ],
        );
        let err = run(&mut kit.bot, &ctx(), &c).unwrap_err();
        assert!(
            named(&testing::calls(), "messages.send").is_empty(),
            "no panel"
        );
        assert!(!kit.bot.db.settings().ready());
        err.message().to_owned()
    }

    #[test]
    fn setup_refuses_dangerous_high_and_bot_roles() {
        assert!(refused_role(role("MODS", 2, P::KICK_MEMBERS)).contains("powers"));
        assert!(refused_role(role("ADMIN", 2, P::ADMINISTRATOR)).contains("powers"));
        assert!(refused_role(role("TOP", 5, P::NONE)).contains("above"));
        assert!(refused_role(role("TOPPER", 8, P::NONE)).contains("above"));
        let mut managed = role("OTHERBOT", 1, P::NONE);
        managed.managed_by = Some("B2".to_owned());
        assert!(refused_role(managed).contains("bot"));
    }

    #[test]
    fn setup_wants_a_text_channel_for_the_panel() {
        let mut kit = Kit::new(T0);
        let c = command(
            "setup",
            &staff(),
            vec![Opt::Channel("channel", channel("VC", "voice"))],
        );
        let err = run(&mut kit.bot, &ctx(), &c).unwrap_err();
        assert!(err.message().contains("pick a text channel"));
        assert!(testing::calls().iter().all(|c| c.name != "roles.create"));
    }
}
