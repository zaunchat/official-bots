//! What happens to a ticket: it is opened, claimed by a staff member, members are added or
//! removed, and it is closed. The commands and the buttons both come here, so a ticket closed
//! with `/ticket close` and one closed with its Close button go the same way.
//!
//! Each step tells the people it concerns (the ticket's members by direct message, the card
//! in the staff channel), adds a line to the transcript, and writes the log channel's line.

use zaun_bot::messages;
use zaun_bot::prelude::*;

use crate::model::{self, Line, Side, Ticket, tag};
use crate::relay::tell_members;
use crate::text::{self, GREEN, ORANGE, VIOLET, card, cut};
use crate::{Tickets, now, store};

/// Opens a ticket for the member who sent the form: first their direct message (without it
/// there is no ticket), then the card in `staff` (the staff channel), then the log.
pub fn open(
    bot: &mut Tickets,
    ctx: &Context,
    staff: String,
    category: Option<String>,
    reason: String,
) {
    let opener = ctx.member.member_id.clone();
    let number = store::load::<u32>(store::COUNTER).unwrap_or(0) + 1;
    let mut t = Ticket {
        number,
        opener: opener.clone(),
        opener_name: ctx.member.display_name.clone(),
        added: Vec::new(),
        category,
        reason,
        opened_at: now(),
        claimed_by: None,
        card: None,
        staff_messages: Vec::new(),
        relays: Vec::new(),
        transcript: Vec::new(),
        dropped: 0,
    };
    // The member's side first: without it there is no ticket.
    if let Err(e) = messages::dm(&opener, &text::welcome(number, &t.reason).build()) {
        let why = if e.detail.as_deref() == Some("dms_closed") {
            "you have turned off messages from bots. Turn them on for this community and try again."
                .to_owned()
        } else {
            format!("I couldn't send you a direct message ({}).", e.code)
        };
        let _ = ctx.reply_ephemeral(format!("I couldn't open your ticket: {why}"));
        return;
    }
    let mut body = card(&t, None);
    if let Some(role) = &bot.settings.staff_role {
        body = body
            .content(format!("{} a new ticket", mention::role(role)))
            .mention_role(role.clone());
    }
    match messages::send(&staff, &body.build(), None) {
        Ok(id) => {
            t.card = Some(id.clone());
            t.staff_messages.push(id);
        }
        Err(e) => log_info!("ticket card not posted: {}", e.code),
    }
    t.log(Line {
        at: t.opened_at,
        author: None,
        name: String::new(),
        side: Side::Note,
        text: format!("opened by {}: {}", t.opener_name, t.reason),
        source: None,
    });
    if let Err(code) = store::save(store::COUNTER, &number) {
        log_info!("ticket counter not saved: {code}");
    }
    store::save_ticket(&t);
    let mut log = vec![
        format!("**Opened by:** {}", mention::member(&opener)),
        format!("**Reason:** {}", cut(&t.reason, 500)),
    ];
    if let Some(c) = &t.category {
        log.push(format!("**Category:** {c}"));
    }
    post_log(
        bot,
        &format!("Ticket {} opened", tag(number)),
        VIOLET,
        &log,
        None,
    );
    bot.open.insert(number, t);
    store::save_open(&bot.open);
    let _ = ctx.reply_ephemeral(format!(
        "Opened ticket **{}**. I sent you a direct message: write there, and the staff will \
         answer there.",
        tag(number)
    ));
}

/// A staff member takes ticket `number` on: the card says so and the members are told.
pub fn claim(bot: &mut Tickets, ctx: &Context, number: u32) {
    let staff = ctx.member.member_id.clone();
    let Some(t) = bot.open.get_mut(&number) else {
        let _ = ctx.reply_ephemeral(format!("Ticket {} is not open.", tag(number)));
        return;
    };
    if let Some(by) = &t.claimed_by {
        let _ = ctx.reply_ephemeral(format!(
            "{} already claimed ticket {}.",
            mention::member(by),
            tag(number)
        ));
        return;
    }
    t.claimed_by = Some(staff.clone());
    t.log(Line {
        at: now(),
        author: Some(staff.clone()),
        name: ctx.member.display_name.clone(),
        side: Side::Note,
        text: format!("claimed by {}", ctx.member.display_name),
        source: None,
    });
    let t = t.clone();
    store::save_ticket(&t);
    if let Some(c) = &t.card {
        let _ = messages::edit(
            &bot.settings.staff_channel.clone().unwrap_or_default(),
            c,
            &card(&t, None).build(),
        );
    }
    tell_members(
        &t,
        &format!(
            "Ticket {}: {} from the staff is looking after it.",
            tag(number),
            ctx.member.display_name
        ),
        None,
    );
    post_log(
        bot,
        &format!("Ticket {} claimed", tag(number)),
        ORANGE,
        &[format!("**By:** {}", mention::member(&staff))],
        None,
    );
    let _ = ctx.reply_ephemeral(format!("You claimed ticket {}.", tag(number)));
}

/// Closes ticket `number`: tells everyone, files the transcript, forgets it. `by_staff` when
/// it was closed from the staff channel, else by one of its members.
pub fn close(
    bot: &mut Tickets,
    ctx: &Context,
    number: u32,
    reason: Option<String>,
    by_staff: bool,
) {
    let Some(mut t) = bot.open.remove(&number) else {
        let _ = ctx.reply_ephemeral(format!("Ticket {} is not open.", tag(number)));
        return;
    };
    let who = &ctx.member;
    let because = reason
        .as_deref()
        .map(|r| format!(": {r}"))
        .unwrap_or_default();
    let how = if by_staff {
        format!("by {} (staff){because}", who.display_name)
    } else {
        format!("by {}{because}", who.display_name)
    };
    t.log(Line {
        at: now(),
        author: Some(who.member_id.clone()),
        name: who.display_name.clone(),
        side: Side::Note,
        text: format!("closed {how}"),
        source: None,
    });
    tell_members(
        &t,
        &format!(
            "Ticket {} is closed {how}. To ask something else, open a new one.",
            tag(number)
        ),
        if by_staff { None } else { Some(&who.member_id) },
    );
    if let (Some(staff), Some(c)) = (bot.settings.staff_channel.clone(), &t.card) {
        let _ = messages::edit(&staff, c, &card(&t, Some(&how)).build());
    }
    let file = bot.settings.log_channel.is_some().then(|| {
        (
            format!("ticket-{:04}.txt", number),
            t.transcript_text().into_bytes(),
        )
    });
    let filed = file.is_some();
    post_log(
        bot,
        &format!("Ticket {} closed", tag(number)),
        GREEN,
        &[
            format!("**Opened by:** {}", mention::member(&t.opener)),
            format!("**Closed:** {}", cut(&how, 600)),
            format!(
                "**Claimed by:** {}",
                t.claimed_by
                    .as_deref()
                    .map_or("nobody".to_owned(), mention::member)
            ),
        ],
        file,
    );
    store::delete_ticket(number);
    store::save_open(&bot.open);
    let note = if filed {
        " Its transcript is in the log channel."
    } else {
        " (No log channel is set, so no transcript was kept.)"
    };
    let _ = ctx.reply_ephemeral(format!(
        "Closed ticket {}.{}",
        tag(number),
        if by_staff { note } else { "" }
    ));
}

/// The staff add `member` to ticket `number` (`add`), or take them out of it. An added member
/// talks with the staff in their own direct message with the bot.
pub fn add_or_remove(
    bot: &mut Tickets,
    ctx: &Context,
    number: u32,
    member: Option<Member>,
    add: bool,
) {
    let Some(member) = member else {
        let _ = ctx.reply_ephemeral("Pick a member.");
        return;
    };
    let Some(t) = bot.open.get_mut(&number) else {
        let _ = ctx.reply_ephemeral(format!("Ticket {} is not open.", tag(number)));
        return;
    };
    let id = member.member_id.clone();
    let answer = if add {
        if t.has_member(&id) {
            format!(
                "{} is already in ticket {}.",
                member.display_name,
                tag(number)
            )
        } else if member.is_bot() {
            "Bots can't be added to a ticket.".to_owned()
        } else if t.added.len() >= model::ADDED_MAX {
            format!(
                "A ticket can have {} members besides its opener.",
                model::ADDED_MAX
            )
        } else {
            let text = format!(
                "The staff added you to ticket {} (opened by {}). Write here to talk to them; \
                 the others in the ticket see it too.",
                tag(number),
                t.opener_name
            );
            match messages::dm(&id, &Reply::new().content(text).build()) {
                Ok(_) => {
                    t.added.push(id.clone());
                    format!("Added {} to ticket {}.", member.display_name, tag(number))
                }
                Err(e) => format!(
                    "I couldn't reach {} by direct message ({}), so they weren't added.",
                    member.display_name, e.code
                ),
            }
        }
    } else if t.opener == id {
        "The opener can't be removed: close the ticket instead.".to_owned()
    } else if t.added.contains(&id) {
        t.added.retain(|m| *m != id);
        let _ = messages::dm(
            &id,
            &Reply::new()
                .content(format!("You were removed from ticket {}.", tag(number)))
                .build(),
        );
        format!(
            "Removed {} from ticket {}.",
            member.display_name,
            tag(number)
        )
    } else {
        format!("{} is not in ticket {}.", member.display_name, tag(number))
    };
    let verb = if add { "added" } else { "removed" };
    t.log(Line {
        at: now(),
        author: Some(ctx.member.member_id.clone()),
        name: ctx.member.display_name.clone(),
        side: Side::Note,
        text: format!("{} {verb} {}", ctx.member.display_name, member.display_name),
        source: None,
    });
    let t = t.clone();
    store::save_ticket(&t);
    if let (Some(staff), Some(c)) = (bot.settings.staff_channel.clone(), &t.card) {
        let _ = messages::edit(&staff, c, &card(&t, None).build());
    }
    let _ = ctx.reply_ephemeral(answer);
}

/// A line in the log channel, with a file (the transcript) when given. Nothing when no log
/// channel is set.
fn post_log(
    bot: &Tickets,
    title: &str,
    color: u32,
    lines: &[String],
    file: Option<(String, Vec<u8>)>,
) {
    let Some(channel) = bot.settings.log_channel.clone() else {
        return;
    };
    let mut reply = Reply::new().silent();
    let embed = EmbedBuilder::new()
        .title(title)
        .color(color)
        .description(lines.join("\n"))
        .timestamp(now());
    if let Some((name, bytes)) = file {
        match messages::upload(&channel, &name, "text/plain", &bytes) {
            Ok(id) => reply = reply.attachment(id),
            Err(e) => log_info!("transcript not uploaded: {}", e.code),
        }
    }
    if let Err(e) = messages::send(&channel, &reply.embed(embed).build(), None) {
        log_info!("ticket log not written: {}", e.code);
    }
}
