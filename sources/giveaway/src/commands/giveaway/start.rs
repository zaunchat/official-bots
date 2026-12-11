//! `/giveaway start prize duration winners [channel] [role] [host-can-win]`: posts the card
//! with the **Enter** button, here (as the answer) or in the channel picked, and arms its end.

use zaun_bot::ChannelHandle;
use zaun_bot::prelude::*;

use crate::model::{self, Giveaway, MAX_RUNNING, Status};
use crate::{Giveaways, duration, lifecycle, now, render, store};

/// Channel kinds a card can be posted in.
const POSTABLE: [&str; 2] = ["text", "announcement"];

/// The answer when the giveaway can't be saved.
const NOT_SAVED: &str = "I can't save a new giveaway right now (my storage is full or not \
                         granted). Ask the community owner.";

pub fn run(bot: &mut Giveaways, _: &Context, command: &CommandInteraction) -> Result {
    let refused = |why: String| format!("I can't start that giveaway: {why}.");
    let prize =
        model::prize(command.option("prize").string().unwrap_or_default()).map_err(refused)?;
    let secs = duration::parse(command.option("duration").string().unwrap_or_default())
        .map_err(refused)?;
    let winners = command
        .get("winners")
        .unwrap_or(1)
        .clamp(1, model::MAX_WINNERS);

    // Where: the channel picked, or this one.
    let (channel, channel_name) = match command.option("channel").id().ok() {
        Some(id) => {
            let resolved = command.option("channel").channel().ok();
            if let Some(c) = resolved
                && !POSTABLE.contains(&c.kind.as_str())
            {
                return Err(format!(
                    "I can't post a giveaway in #{}: pick a text channel.",
                    c.name
                )
                .into());
            }
            (id.to_owned(), resolved.map(|c| c.name.clone()))
        }
        None => (
            command.channel_id().to_owned(),
            command.channel().fetch().ok().map(|c| c.name),
        ),
    };
    let here = channel == command.channel_id();
    // A role to enter, unless it is @everyone (which everyone has anyway).
    let (role, role_name) = match (
        command.option("role").id().ok(),
        command.option("role").role().ok(),
    ) {
        (Some(_), Some(r)) if r.name == "@everyone" => (None, None),
        (Some(id), r) => (Some(id.to_owned()), r.map(|r| r.name.clone())),
        (None, _) => (None, None),
    };

    let running = store::all().iter().filter(|g| g.is_running()).count();
    if running >= MAX_RUNNING {
        return Err(format!(
            "{MAX_RUNNING} giveaways are running already, the most at once. End or cancel one \
             first (`/giveaway list`)."
        )
        .into());
    }
    let number = store::next_number().map_err(|code| {
        log_info!("giveaway number not saved: {code}");
        NOT_SAVED
    })?;
    let t = now();
    let mut g = Giveaway {
        number,
        prize,
        winners,
        channel: channel.clone(),
        channel_name,
        message: None,
        host: command.member().member_id.clone(),
        host_name: command.member().display_name.clone(),
        host_can_win: command.get::<bool>("host-can-win").unwrap_or(true),
        role,
        role_name,
        started_at: t,
        ends_at: t + secs,
        status: Status::Running,
        ended_at: None,
        entries: 0,
        drawn: Vec::new(),
        rerolled: Vec::new(),
    };
    store::save(&g).map_err(|code| {
        log_info!("giveaway #{number} not saved: {code}");
        NOT_SAVED
    })?;

    // Here, the card is the answer; elsewhere, it is posted there and the answer says so.
    let card = render::card(&g, t);
    let posted = if here {
        command.reply(card).map_err(|e| e.code)
    } else {
        ChannelHandle::new(channel.as_str())
            .send(card)
            .map(Some)
            .map_err(|e| e.code)
    };
    g.message = posted.map_err(|code| {
        store::delete(number);
        format!(
            "I couldn't post the giveaway there ({code}): check that I can see that channel, \
             send messages and embed links in it."
        )
    })?;
    if let Err(code) = store::save(&g) {
        log_info!("card of #{number} not saved: {code}");
    }
    lifecycle::arm_end(bot, &g);
    bot.cards.entry(number).or_default().last_ms = Some(crate::now_ms());
    if !here {
        let place = g
            .channel_name
            .as_deref()
            .map_or_else(|| "the channel you picked".to_owned(), |n| format!("#{n}"));
        super::tell(
            command,
            format!(
                "🎁 Giveaway #{number} is up in {place}. It ends {}.",
                duration::until(secs)
            ),
        );
    }
    Ok(())
}
