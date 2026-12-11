//! `/verify panel [channel]`: posts the panel again (the old one is deleted), in another channel
//! when one is given.

use zaun_bot::prelude::*;

use crate::settings::Settings;
use crate::{Verify, text};

/// Deletes the posted panel, if any.
pub fn remove(ctx: &Context, s: &Settings) {
    if let (Some(channel), Some(message)) = (s.channel.as_deref(), s.panel.as_deref()) {
        let _ = ctx.channel(channel).messages().delete(message);
    }
}

/// Posts the panel in the settings' channel and remembers it.
///
/// # Errors
/// A sentence for the staff when it can't be posted.
pub fn post(ctx: &Context, s: &mut Settings) -> Result<(), String> {
    let channel = s
        .channel
        .clone()
        .ok_or_else(|| text::NOT_SET_UP.to_owned())?;
    let id = ctx
        .channel(channel.clone())
        .send(text::panel())
        .map_err(|e| {
            format!(
                "I couldn't post the panel in {} ({}): I need to see it, send messages and embed \
             links there.",
                mention::channel(&channel),
                e.code
            )
        })?;
    s.panel = Some(id);
    Ok(())
}

pub fn run(bot: &mut Verify, ctx: &Context, command: &CommandInteraction) -> Result {
    let mut s = bot.db.settings();
    if !s.ready() {
        return Err(text::NOT_SET_UP.into());
    }
    remove(ctx, &s);
    if let Ok(id) = command.option("channel").id() {
        s.channel = Some(id.to_owned());
    }
    post(ctx, &mut s)?;
    bot.db.save_settings(&s)?;
    let at = s
        .channel
        .as_deref()
        .map(mention::channel)
        .unwrap_or_default();
    super::tell(command, format!("The panel is up in {at}."))
}
