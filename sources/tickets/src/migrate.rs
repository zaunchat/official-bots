//! The first start after an update from Tickets 1.0 (see [`crate::legacy`]): 1.0's settings
//! become 2.0's, and each ticket 1.0 still had open is closed gracefully: its members are
//! told by direct message, its staff card says so, and its transcript goes to the log
//! channel. 1.0's keys are deleted afterwards, so this runs once.

use zaun_bot::prelude::*;
use zaun_bot::raw::messages;
use zaun_bot::text::color::GRAY;
use zaun_bot::time::now_ms;

use crate::legacy::{self, OldSettings, OldTicket};
use crate::{Tickets, store, text};

/// Moves 1.0's data over, when there is any.
pub fn run(bot: &mut Tickets, ctx: &Context) {
    let Some(old) = store::load::<OldSettings>(store::OLD_SETTINGS) else {
        return;
    };
    let settings = legacy::settings(&old);
    if let Err(code) = store::save(store::CONFIG, &settings) {
        log_info!("1.0 settings not moved over: {code}; trying again at the next start");
        return;
    }
    bot.settings = settings;
    let numbers: Vec<u32> = store::load(store::OLD_OPEN).unwrap_or_default();
    for n in &numbers {
        if let Some(t) = store::load::<OldTicket>(&store::old_ticket_key(*n)) {
            close_old(bot, ctx, &old, &t);
        }
        store::delete(&store::old_ticket_key(*n));
    }
    store::delete(store::OLD_OPEN);
    store::delete(store::OLD_SETTINGS);
    log_info!(
        "moved over from Tickets 1.0: {} open tickets closed; set up a category with /tickets setup",
        numbers.len()
    );
}

/// Closes one 1.0 ticket: members told, card marked, transcript logged.
fn close_old(bot: &Tickets, ctx: &Context, old: &OldSettings, t: &OldTicket) {
    let tag = crate::model::tag(t.number);
    let words = format!(
        "Ticket {tag} is closed: Tickets now gives each ticket its own private channel, and \
         conversations by direct message have ended. If you still need help, open a new \
         ticket from the panel in the community."
    );
    for m in t.members() {
        if let Err(e) = ctx.dm(&m, words.clone()) {
            log_info!("1.0 ticket {} not announced to {m}: {}", t.number, e.code);
        }
    }
    if let (Some(staff), Some(card)) = (&old.staff_channel, &t.card) {
        let body = CreateMessage::new().embed(
            CreateEmbed::new()
                .title(format!("Ticket {tag} (closed)"))
                .color(GRAY)
                .description(format!(
                    "**Opened by:** {}\n**Closed:** when Tickets moved to private ticket \
                     channels. Its members were told to open a new ticket if they still need \
                     help.",
                    mention::member(&t.opener)
                )),
        );
        let _ = messages::edit(staff, card, &body.build());
    }
    let Some(log) = &bot.settings.log_channel else {
        return;
    };
    let file = t.transcript_text(now_ms());
    let mut reply = CreateMessage::new().silent().embed(text::log_entry(
        &format!("Ticket {tag} closed"),
        GRAY,
        &[
            format!("**Opened by:** {}", mention::member(&t.opener)),
            "**Closed:** Tickets 2.0 moved tickets into private channels".to_owned(),
        ],
    ));
    match messages::upload(
        log,
        &format!("ticket-{:04}.txt", t.number),
        "text/plain",
        file.as_bytes(),
    ) {
        Ok(id) => reply = reply.attachment(id),
        Err(e) => log_info!(
            "1.0 ticket {} transcript not uploaded: {}",
            t.number,
            e.code
        ),
    }
    let _ = ctx.channel(log.as_str()).send(reply);
}
