//! `/verify unlock channel`: undoes `/verify lock` on a channel. The bits a lock set go back to
//! following the roles, for `@everyone`, the Verified role and me; an override left empty is
//! removed.

use zaun_bot::channel_admin::{EVERYONE, channels};
use zaun_bot::prelude::*;

use crate::{Verify, text};

pub fn run(bot: &mut Verify, ctx: &Context, command: &CommandInteraction) -> Result {
    let s = bot.db.settings();
    let role = s.role.clone().ok_or(text::NOT_SET_UP)?;
    let (channel, kind, name) = super::channel_of(ctx, command, "channel")?;
    let bits = super::lock_bits(&kind).ok_or_else(|| format!("I can't unlock #{name}."))?;
    let me = ctx
        .me()
        .ok_or("I'm still starting. Try again in a moment.")?;
    let current = channels::overrides(&channel)?;
    let (mut set, mut remove) = (Vec::new(), Vec::new());
    for target in [
        OverrideTarget::Role(EVERYONE.to_owned()),
        OverrideTarget::Role(role.clone()),
        OverrideTarget::Member(me.member_id.clone()),
    ] {
        let Some(now) = super::find(&current, &target) else {
            continue;
        };
        let next = OverrideEdit::new().inherit(bits).apply(target, Some(now));
        if next.allow == 0 && next.deny == 0 {
            remove.push(next.target);
        } else {
            set.push(next);
        }
    }
    if set.is_empty() && remove.is_empty() {
        return super::tell(command, format!("#{name} isn't locked."));
    }
    channels::set_overrides(&channel, &set, &remove).map_err(|e| {
        format!(
            "I couldn't unlock #{name} ({}): I need Manage Roles there.",
            e.code
        )
    })?;
    super::tell(command, format!("🔓 #{name} is open to everyone again."))
}
