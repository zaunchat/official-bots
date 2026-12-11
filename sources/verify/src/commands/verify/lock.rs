//! `/verify lock channel`: keeps a channel for verified members. `@everyone` may no longer see
//! it (nor write in it), the Verified role may, and so may I, through my own override, so I
//! keep managing it. Only these bits change; other overrides stay. The panel's channel can't
//! be locked: new members must see it.

use zaun_bot::channel_admin::{EVERYONE, channels};
use zaun_bot::prelude::*;

use crate::{Verify, text};

pub fn run(bot: &mut Verify, ctx: &Context, command: &CommandInteraction) -> Result {
    let s = bot.db.settings();
    let role = s.role.clone().ok_or(text::NOT_SET_UP)?;
    let (channel, kind, name) = super::channel_of(ctx, command, "channel")?;
    if s.channel.as_deref() == Some(channel.as_str()) {
        return Err("That's the panel's channel: new members need to see it.".into());
    }
    let bits = super::lock_bits(&kind).ok_or_else(|| format!("I can't lock #{name}."))?;
    let me = ctx
        .me()
        .ok_or("I'm still starting. Try again in a moment.")?;
    let current = channels::overrides(&channel)?;
    let set: Vec<PermissionOverride> = [
        (
            OverrideTarget::Role(EVERYONE.to_owned()),
            OverrideEdit::new().deny(bits),
        ),
        (
            OverrideTarget::Role(role.clone()),
            OverrideEdit::new().allow(bits),
        ),
        (
            OverrideTarget::Member(me.member_id.clone()),
            OverrideEdit::new().allow(bits),
        ),
    ]
    .into_iter()
    .map(|(target, edit)| {
        let now = super::find(&current, &target);
        edit.apply(target, now)
    })
    .collect();
    channels::set_overrides(&channel, &set, &[]).map_err(|e| {
        format!(
            "I couldn't lock #{name} ({}): I need Manage Roles there, and to see it (and send \
             messages) myself.",
            e.code
        )
    })?;
    super::tell(
        command,
        format!(
            "🔒 #{name} is now for {} only. (If it followed its category's permissions, it now \
             has its own.)",
            mention::role(&role)
        ),
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::testing;
    use zaun_bot::types::HostError;

    use super::*;
    use crate::commands::verify::unlock;
    use crate::testkit::{BOT_MEMBER, Kit, Opt, PANEL, ROLE, channel, command, ctx, member, named};

    const VIEW: u64 = 1;
    const SEND: u64 = 1 << 16;
    const REACT: u64 = 1 << 21;

    fn o(target: OverrideTarget, allow: u64, deny: u64) -> PermissionOverride {
        PermissionOverride {
            target,
            allow,
            deny,
        }
    }
    fn everyone() -> OverrideTarget {
        OverrideTarget::Role(EVERYONE.to_owned())
    }
    fn verified() -> OverrideTarget {
        OverrideTarget::Role(ROLE.to_owned())
    }
    fn me() -> OverrideTarget {
        OverrideTarget::Member(BOT_MEMBER.to_owned())
    }

    fn lock(kit: &mut Kit, ch: Channel) -> Result {
        let c = command(
            "lock",
            &member("STAFF", &[]),
            vec![Opt::Channel("channel", ch)],
        );
        run(&mut kit.bot, &ctx(), &c)
    }

    #[test]
    fn locking_hides_the_channel_from_everyone_but_verified_members_and_me() {
        let mut kit = Kit::ready(1, |_| {});
        // @everyone could already add reactions there: that stays.
        testing::answer(
            "channels.overrides",
            Ok::<Vec<PermissionOverride>, HostError>(vec![o(everyone(), REACT, 0)]),
        );
        lock(&mut kit, channel("GENERAL", "text")).unwrap();
        let calls = testing::calls();
        let set = named(&calls, "channels.set_overrides");
        assert_eq!(set[0].args[0], "\"GENERAL\"");
        let expected = vec![
            o(everyone(), REACT, VIEW | SEND),
            o(verified(), VIEW | SEND, 0),
            o(me(), VIEW | SEND, 0),
        ];
        assert_eq!(set[0].args[1], format!("{expected:?}"));
        assert_eq!(set[0].args[2], "[]");
    }

    #[test]
    fn voice_and_categories_lock_only_seeing() {
        let mut kit = Kit::ready(1, |_| {});
        lock(&mut kit, channel("CAT", "category")).unwrap();
        let calls = testing::calls();
        let expected = vec![
            o(everyone(), 0, VIEW),
            o(verified(), VIEW, 0),
            o(me(), VIEW, 0),
        ];
        assert_eq!(
            named(&calls, "channels.set_overrides")[0].args[1],
            format!("{expected:?}")
        );
    }

    #[test]
    fn the_panel_channel_and_an_unset_bot_are_refused() {
        let mut kit = Kit::ready(1, |_| {});
        let err = lock(&mut kit, channel(PANEL, "text")).unwrap_err();
        assert!(err.message().contains("panel's channel"));
        let mut bare = Kit::new(1);
        assert!(lock(&mut bare, channel("GENERAL", "text")).is_err());
        assert!(named(&testing::calls(), "channels.set_overrides").is_empty());
    }

    #[test]
    fn unlocking_gives_the_bits_back_to_the_roles() {
        let mut kit = Kit::ready(1, |_| {});
        testing::answer(
            "channels.overrides",
            Ok::<Vec<PermissionOverride>, HostError>(vec![
                o(everyone(), REACT, VIEW | SEND),
                o(verified(), VIEW | SEND, 0),
                o(me(), VIEW | SEND, 0),
            ]),
        );
        let c = command(
            "unlock",
            &member("STAFF", &[]),
            vec![Opt::Channel("channel", channel("GENERAL", "text"))],
        );
        unlock::run(&mut kit.bot, &ctx(), &c).unwrap();
        let calls = testing::calls();
        let set = named(&calls, "channels.set_overrides");
        assert_eq!(
            set[0].args[1],
            format!("{:?}", vec![o(everyone(), REACT, 0)])
        );
        assert_eq!(set[0].args[2], format!("{:?}", vec![verified(), me()]));
        // Nothing locked: nothing changed.
        let c = command(
            "unlock",
            &member("STAFF", &[]),
            vec![Opt::Channel("channel", channel("GENERAL", "text"))],
        );
        unlock::run(&mut kit.bot, &ctx(), &c).unwrap();
        assert!(named(&testing::calls(), "channels.set_overrides").is_empty());
    }
}
