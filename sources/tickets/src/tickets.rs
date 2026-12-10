//! What happens to a ticket, with the host: it is opened (its own channel), claimed, closed,
//! reopened, its members change, it is renamed, its transcript is filed, and its channel is
//! deleted. The commands and the buttons both come here, so a ticket closed with
//! `/ticket close` and one closed with its button go the same way.
//!
//! Who sees a ticket is the channel's permission overrides: in a category, the category's
//! (`@everyone` kept out, the staff and the bot let in) plus one for each of its members;
//! without one, the bot sets all of them on the channel.

use zaun_bot::channel_admin::{ChannelEdit, NewChannel, OverrideTarget, channels};
use zaun_bot::prelude::*;
use zaun_bot::{community, messages, timers};

use crate::model::{self, Status, Ticket, tag};
use crate::text::{self, GRAY, GREEN, ORANGE, RED, VIOLET, cut};
use crate::{Tickets, now, store, transcript};

/// How long a deleted ticket's channel stays, so its members see why it goes.
pub const DELETE_AFTER_MS: u64 = 5_000;
/// The timer that deletes ticket `n`'s channel.
pub const DELETE_TAG: &str = "delete:";
/// `ADMINISTRATOR` or `MANAGE_CHANNELS`: members whose roles give either are staff everywhere.
const MANAGER: u64 = (1 << 12) | (1 << 1);

/// Answers the member, after a [`Context::defer`] when there was one.
pub fn answer(ctx: &Context, deferred: bool, text: impl Into<String>) {
    let text = text.into();
    let _ = if deferred {
        ctx.edit_original(Reply::new().content(text))
    } else {
        ctx.reply_ephemeral(text).map(drop)
    };
}

/// Whether the member who acted works on tickets of type `kind`: one of its staff roles, a
/// role that gives `ADMINISTRATOR` or `MANAGE_CHANNELS`, or someone who set tickets up.
pub fn is_staff(bot: &Tickets, member: &Member, kind: &str) -> bool {
    let roles = &member.role_ids;
    if bot.settings.is_staff(kind, &member.member_id, roles, false) {
        return true;
    }
    community::list_roles().is_ok_and(|all| {
        all.iter()
            .any(|r| roles.contains(&r.role_id) && r.permissions & MANAGER != 0)
    })
}

/// The ticket whose channel the interaction came from.
pub fn here(bot: &Tickets, ctx: &Context) -> Option<u32> {
    bot.by_channel(&ctx.channel_id)
}

/// Opens a ticket of type `kind` for the member who asked: its channel, its overrides, the
/// welcome message, the log. The interaction was deferred (ephemeral).
pub fn open(bot: &mut Tickets, ctx: &Context, kind: &str, reason: String) {
    let Some(me) = bot.me.clone() else {
        answer(ctx, true, "I'm still starting. Try again in a moment.");
        return;
    };
    let Some(t_kind) = bot.settings.kind(kind).cloned() else {
        answer(
            ctx,
            true,
            "This kind of ticket no longer exists. Ask the staff for a new panel.",
        );
        return;
    };
    let opener = ctx.member.member_id.clone();
    let mine = model::open_count(bot.tickets.values(), &opener, kind);
    if mine >= usize::from(bot.settings.limit) {
        let yours: Vec<String> = bot
            .tickets
            .values()
            .filter(|t| t.opener == opener && t.kind == kind && t.status == Status::Open)
            .map(|t| text::channel(&t.channel))
            .collect();
        answer(
            ctx,
            true,
            format!(
                "You already have an open {} ticket: {}.",
                t_kind.name,
                yours.join(", ")
            ),
        );
        return;
    }
    let number = store::next_number();
    let staff = bot.settings.staff_roles(kind);
    let name = bot.settings.channel_name(number, &ctx.member.display_name);
    let topic = format!(
        "Ticket {} · {} · {}",
        tag(number),
        t_kind.name,
        cut(&reason, 200)
    );
    let mut new = NewChannel::text(name).topic(topic);
    new = match &t_kind.category {
        // Synced with the category: the staff and the bot see it as they see the category.
        Some(cat) => new.parent(cat.clone()),
        None => new.overrides(model::private_overrides(&me, &staff, &opener)),
    };
    let channel = match new.create() {
        Ok(c) => c.channel_id,
        Err(e) => {
            log_info!(
                "ticket {number}: channel not created: {} {:?}",
                e.code,
                e.detail
            );
            answer(
                ctx,
                true,
                format!(
                    "I couldn't make your ticket's channel ({}). Tell the staff: I need Manage \
                 Channels and Manage Roles, and to see the tickets category.",
                    e.code
                ),
            );
            return;
        }
    };
    let mut t = Ticket {
        number,
        channel: channel.clone(),
        kind: kind.to_owned(),
        opener: opener.clone(),
        opener_name: ctx.member.display_name.clone(),
        reason,
        opened_at: now(),
        status: Status::Open,
        added: Vec::new(),
        claimed_by: None,
        closed_by: None,
        close_reason: None,
        closed_at: None,
        welcome: None,
    };
    // In a category, the opener gets their own override; without one it was set at creation.
    let let_in = t_kind.category.is_none()
        || channels::set_overrides(&channel, &[model::member_override(&opener, true)], &[])
            .map_err(|e| log_info!("ticket {number}: opener not let in: {}", e.code))
            .is_ok();
    match messages::send(
        &channel,
        &text::welcome(&t, &t_kind.name, &staff).build(),
        None,
    ) {
        Ok(id) => t.welcome = Some(id),
        Err(e) => log_info!("ticket {number}: welcome not posted: {}", e.code),
    }
    if !let_in {
        let _ = messages::send(&channel, &text::notice(ORANGE, format!(
            "I couldn't give {} access to this channel: Zaun lets me change only members below \
             my role. Staff: move the Tickets role above their roles, then `/ticket add` them.",
            mention::member(&opener)
        )).build(), None);
    }
    bot.tickets.insert(number, t.clone());
    store::save_ticket(&t, &bot.tickets);
    post_log(
        bot,
        &format!("Ticket {} opened", tag(number)),
        VIOLET,
        &[
            format!("**Opened by:** {}", mention::member(&opener)),
            format!("**Type:** {}", t_kind.name),
            format!("**Channel:** {}", text::channel(&channel)),
            format!("**Reason:** {}", cut(&t.reason, 500)),
        ],
        None,
    );
    let note = if let_in {
        String::new()
    } else {
        " (I couldn't add you to it myself; if you can't open it, the staff will add you.)".into()
    };
    answer(
        ctx,
        true,
        format!("Your ticket is open: {}.{note}", text::channel(&channel)),
    );
}

/// Edits the welcome message to match the ticket (claimed, closed).
fn refresh_welcome(bot: &Tickets, t: &Ticket) {
    if let Some(w) = &t.welcome {
        let kind = bot.kind_name(&t.kind);
        let staff = bot.settings.staff_roles(&t.kind);
        let _ = messages::edit(&t.channel, w, &text::welcome(t, &kind, &staff).build());
    }
}

/// A staff member takes ticket `n` on.
pub fn claim(bot: &mut Tickets, ctx: &Context, n: u32) {
    let Some(mut t) = bot.tickets.get(&n).cloned() else {
        let _ = ctx.reply_ephemeral("This ticket is gone.");
        return;
    };
    if !is_staff(bot, &ctx.member, &t.kind) {
        let _ = ctx.reply_ephemeral("Only the staff can claim tickets.");
        return;
    }
    if let Err(why) = t.claim(&ctx.member.member_id) {
        let _ = ctx.reply_ephemeral(why);
        return;
    }
    let _ = ctx.reply(text::notice(
        ORANGE,
        format!(
            "🙋 {} claimed this ticket and will look after it.",
            mention::member(&ctx.member.member_id)
        ),
    ));
    refresh_welcome(bot, &t);
    post_log(
        bot,
        &format!("Ticket {} claimed", tag(n)),
        ORANGE,
        &[format!(
            "**By:** {}",
            mention::member(&ctx.member.member_id)
        )],
        None,
    );
    bot.save(t);
}

/// Who may close ticket `t`: the staff, and its members.
fn may_close(bot: &Tickets, member: &Member, t: &Ticket) -> bool {
    t.has_member(&member.member_id) || is_staff(bot, member, &t.kind)
}

/// Asks the member who pressed Close to confirm.
pub fn ask_close(bot: &Tickets, ctx: &Context, n: u32) {
    match bot.tickets.get(&n) {
        Some(t) if t.status != Status::Open => {
            let _ = ctx.reply_ephemeral("This ticket is already closed.");
        }
        Some(t) if may_close(bot, &ctx.member, t) => {
            let _ = ctx.reply_ephemeral(text::confirm_close(n));
        }
        Some(_) => {
            let _ = ctx.reply_ephemeral("Only the staff and the ticket's members can close it.");
        }
        None => {
            let _ = ctx.reply_ephemeral("This ticket is gone.");
        }
    }
}

/// Closes ticket `n`: its members keep reading but no longer write, the channel is renamed
/// `closed-0042`, and the staff get Reopen, Transcript and Delete.
pub fn close(bot: &mut Tickets, ctx: &Context, n: u32, reason: Option<String>) {
    let Some(mut t) = bot.tickets.get(&n).cloned() else {
        let _ = ctx.reply_ephemeral("This ticket is gone.");
        return;
    };
    if !may_close(bot, &ctx.member, &t) {
        let _ = ctx.reply_ephemeral("Only the staff and the ticket's members can close it.");
        return;
    }
    if let Err(why) = t.close(&ctx.member.member_id, reason, now()) {
        let _ = ctx.reply_ephemeral(why);
        return;
    }
    let _ = ctx.defer(true);
    set_member_overrides(&t);
    if let Err(e) = ChannelEdit::new()
        .name(model::closed_name(n))
        .apply(&t.channel)
    {
        log_info!("ticket {n}: not renamed: {}", e.code);
    }
    let _ = messages::send(&t.channel, &text::closed(&t).build(), None);
    refresh_welcome(bot, &t);
    let mut lines = vec![
        format!("**Opened by:** {}", mention::member(&t.opener)),
        format!("**Closed by:** {}", mention::member(&ctx.member.member_id)),
    ];
    if let Some(r) = &t.close_reason {
        lines.push(format!("**Reason:** {}", cut(r, 500)));
    }
    post_log(
        bot,
        &format!("Ticket {} closed", tag(n)),
        GREEN,
        &lines,
        None,
    );
    bot.save(t);
    answer(ctx, true, format!("Closed ticket {}.", tag(n)));
}

/// Sets each member's override for the ticket's state. Failures are logged.
fn set_member_overrides(t: &Ticket) {
    for o in t.member_overrides() {
        if let Err(e) = channels::set_overrides(&t.channel, &[o], &[]) {
            log_info!(
                "ticket {}: a member's access not changed: {}",
                t.number,
                e.code
            );
        }
    }
}

/// Opens closed ticket `n` again (staff).
pub fn reopen(bot: &mut Tickets, ctx: &Context, n: u32) {
    let Some(mut t) = bot.tickets.get(&n).cloned() else {
        let _ = ctx.reply_ephemeral("This ticket is gone.");
        return;
    };
    if !is_staff(bot, &ctx.member, &t.kind) {
        let _ = ctx.reply_ephemeral("Only the staff can reopen tickets.");
        return;
    }
    if let Err(why) = t.reopen() {
        let _ = ctx.reply_ephemeral(why);
        return;
    }
    let _ = ctx.defer(false);
    set_member_overrides(&t);
    let name = bot.settings.channel_name(n, &t.opener_name);
    if let Err(e) = ChannelEdit::new().name(name).apply(&t.channel) {
        log_info!("ticket {n}: not renamed: {}", e.code);
    }
    refresh_welcome(bot, &t);
    let _ = ctx.edit_original(text::notice(
        ORANGE,
        format!(
            "🔓 {} reopened this ticket.",
            mention::member(&ctx.member.member_id)
        ),
    ));
    post_log(
        bot,
        &format!("Ticket {} reopened", tag(n)),
        ORANGE,
        &[format!(
            "**By:** {}",
            mention::member(&ctx.member.member_id)
        )],
        None,
    );
    bot.save(t);
}

/// Files ticket `n`'s transcript in the log channel now (staff), or here without one.
pub fn file_transcript(bot: &Tickets, ctx: &Context, n: u32) {
    let Some(t) = bot.tickets.get(&n).cloned() else {
        let _ = ctx.reply_ephemeral("This ticket is gone.");
        return;
    };
    if !is_staff(bot, &ctx.member, &t.kind) {
        let _ = ctx.reply_ephemeral("Only the staff can save a transcript.");
        return;
    }
    let _ = ctx.defer(true);
    let file = build_transcript(bot, &t);
    let target = bot
        .settings
        .log_channel
        .clone()
        .unwrap_or_else(|| t.channel.clone());
    let saved = upload(&target, &t, file).and_then(|id| {
        let body = Reply::new()
            .silent()
            .embed(text::log_entry(
                &format!("Transcript of ticket {}", tag(n)),
                GRAY,
                &[format!(
                    "**Saved by:** {}",
                    mention::member(&ctx.member.member_id)
                )],
            ))
            .attachment(id);
        messages::send(&target, &body.build(), None).map_err(|e| e.code)
    });
    match saved {
        Ok(_) => answer(
            ctx,
            true,
            format!("The transcript is in {}.", text::channel(&target)),
        ),
        Err(code) => answer(
            ctx,
            true,
            format!("I couldn't post the transcript ({code})."),
        ),
    }
}

/// Uploads a transcript file to `channel`; the attachment id.
fn upload(channel: &str, t: &Ticket, file: String) -> Result<String, String> {
    messages::upload(
        channel,
        &transcript::file_name(t.number),
        "text/markdown",
        file.as_bytes(),
    )
    .map_err(|e| e.code)
}

/// The transcript of `t`: its channel's messages, oldest first.
pub fn build_transcript(bot: &Tickets, t: &Ticket) -> String {
    let mut all: Vec<Message> = Vec::new();
    let mut before = None;
    let mut skipped = 0;
    while let Ok(page) = messages::history(&t.channel, before, 100) {
        let Some(oldest) = page.iter().map(|m| m.sequence).min() else {
            break;
        };
        before = Some(oldest);
        if all.len() >= transcript::MESSAGES_MAX {
            skipped += page.len();
        } else {
            all.extend(page);
        }
        if skipped > 100_000 {
            break;
        }
    }
    all.sort_by_key(|m| m.sequence);
    all.dedup_by_key(|m| m.sequence);
    let names = std::cell::RefCell::new(std::collections::HashMap::<String, (String, bool)>::new());
    names
        .borrow_mut()
        .insert(t.opener.clone(), (t.opener_name.clone(), false));
    let name_of = |id: &str| -> (String, bool) {
        if let Some(n) = names.borrow().get(id) {
            return n.clone();
        }
        let n = community::get_member(id).map_or_else(
            |_| (id.to_owned(), false),
            |m| (m.display_name.clone(), m.bot_id.is_some()),
        );
        names.borrow_mut().insert(id.to_owned(), n.clone());
        n
    };
    let lines: Vec<transcript::Line> = all
        .iter()
        .map(|m| {
            let (author, bot_author) = name_of(&m.author_id);
            transcript::Line {
                at: m.created_at,
                author,
                bot: bot_author,
                text: m.content.clone(),
                embeds: m
                    .embeds
                    .iter()
                    .map(|e| match (&e.title, &e.description) {
                        (Some(t), Some(d)) => format!("{t}: {d}"),
                        (Some(x), None) | (None, Some(x)) => x.clone(),
                        (None, None) => String::new(),
                    })
                    .filter(|e| !e.is_empty())
                    .collect(),
                files: m.attachments.iter().map(|a| a.name.clone()).collect(),
                edited: m.edited_at.is_some(),
            }
        })
        .collect();
    let names_now = |id: &str| name_of(id).0;
    transcript::render(t, &bot.kind_name(&t.kind), &names_now, &lines, skipped)
}

/// Starts deleting closed ticket `n` (staff): a notice now, the channel in a few seconds.
pub fn delete(bot: &mut Tickets, ctx: &Context, n: u32) {
    let Some(mut t) = bot.tickets.get(&n).cloned() else {
        let _ = ctx.reply_ephemeral("This ticket is gone.");
        return;
    };
    if !is_staff(bot, &ctx.member, &t.kind) {
        let _ = ctx.reply_ephemeral("Only the staff can delete tickets.");
        return;
    }
    if let Err(why) = t.delete() {
        let _ = ctx.reply_ephemeral(why);
        return;
    }
    if let Err(e) = timers::after(DELETE_AFTER_MS, &format!("{DELETE_TAG}{n}")) {
        let _ = ctx.reply_ephemeral(format!("I couldn't start the deletion ({}).", e.code));
        return;
    }
    let _ = ctx.reply(text::notice(
        RED,
        format!(
            "⛔ {} is deleting this ticket. The channel goes in {} seconds.",
            mention::member(&ctx.member.member_id),
            DELETE_AFTER_MS / 1000
        ),
    ));
    bot.save(t);
}

/// The timer fired: files the transcript (log channel, and the opener when the community
/// wants), deletes the channel and forgets the ticket.
pub fn finish_delete(bot: &mut Tickets, n: u32) {
    let Some(t) = bot.tickets.get(&n).cloned() else {
        return;
    };
    let file = build_transcript(bot, &t);
    if let Some(log) = bot.settings.log_channel.clone() {
        let lines = [
            format!("**Opened by:** {}", mention::member(&t.opener)),
            format!(
                "**Claimed by:** {}",
                t.claimed_by
                    .as_deref()
                    .map_or("nobody".to_owned(), mention::member)
            ),
        ];
        post_log(
            bot,
            &format!("Ticket {} deleted", tag(n)),
            RED,
            &lines,
            Some((&log, &t, file.clone())),
        );
    }
    if bot.settings.dm_transcript {
        send_to_opener(&t, file);
    }
    match channels::delete(&t.channel) {
        Ok(()) => {}
        Err(e) if e.code == "NOT_FOUND" => {}
        Err(e) => {
            log_info!("ticket {n}: channel not deleted: {}", e.code);
            let _ = messages::send(
                &t.channel,
                &text::notice(
                    RED,
                    format!(
                        "I couldn't delete this channel ({}): I need Manage Channels here.",
                        e.code
                    ),
                )
                .build(),
                None,
            );
        }
    }
    bot.tickets.remove(&n);
    store::forget_ticket(n, &bot.tickets);
}

/// The transcript, by direct message to the opener. Failures are logged.
fn send_to_opener(t: &Ticket, file: String) {
    let Ok(dm) = zaun_bot::dms::open(&t.opener) else {
        log_info!("ticket {}: no direct message with the opener", t.number);
        return;
    };
    let body = upload(&dm.channel_id, t, file).map(|id| {
        Reply::new()
            .content(format!("The transcript of your ticket {}.", tag(t.number)))
            .attachment(id)
    });
    match body {
        Ok(b) => {
            let _ = messages::send(&dm.channel_id, &b.build(), None);
        }
        Err(code) => log_info!(
            "ticket {}: transcript not sent to the opener: {code}",
            t.number
        ),
    }
}

/// Adds `member` to ticket `n` (`add`), or takes them out (staff).
pub fn add_or_remove(bot: &mut Tickets, ctx: &Context, n: u32, member: &Member, add: bool) {
    let Some(mut t) = bot.tickets.get(&n).cloned() else {
        let _ = ctx.reply_ephemeral("This ticket is gone.");
        return;
    };
    if !is_staff(bot, &ctx.member, &t.kind) {
        let _ = ctx.reply_ephemeral("Only the staff can add or remove members.");
        return;
    }
    let id = member.member_id.clone();
    let result = if add {
        if t.has_member(&id) {
            Err(format!(
                "{} is already in this ticket.",
                member.display_name
            ))
        } else if t.added.len() >= model::ADDED_MAX {
            Err(format!(
                "A ticket can have {} members besides its opener.",
                model::ADDED_MAX
            ))
        } else {
            channels::set_overrides(
                &t.channel,
                &[model::member_override(&id, t.status == Status::Open)],
                &[],
            )
            .map(|()| t.added.push(id.clone()))
            .map_err(|e| refusal(&e, &member.display_name))
        }
    } else if t.opener == id {
        Err("The opener can't be removed: close the ticket instead.".to_owned())
    } else if !t.added.contains(&id) {
        Err(format!("{} is not in this ticket.", member.display_name))
    } else {
        channels::set_overrides(&t.channel, &[], &[OverrideTarget::Member(id.clone())])
            .map(|()| t.added.retain(|m| *m != id))
            .map_err(|e| refusal(&e, &member.display_name))
    };
    match result {
        Ok(()) => {
            let verb = if add { "added" } else { "removed" };
            let _ = ctx.reply(text::notice(
                VIOLET,
                format!(
                    "{} {verb} {}.",
                    mention::member(&ctx.member.member_id),
                    mention::member(&id)
                ),
            ));
            refresh_welcome(bot, &t);
            bot.save(t);
        }
        Err(why) => {
            let _ = ctx.reply_ephemeral(why);
        }
    }
}

/// Why the host refused to change `name`'s access, in words.
fn refusal(e: &HostError, name: &str) -> String {
    if e.code == "FORBIDDEN" {
        format!(
            "I can't change {name}'s access: Zaun lets me change only members below my role \
             (never the owner). Move the Tickets role above theirs."
        )
    } else {
        format!("I couldn't change {name}'s access ({}).", e.code)
    }
}

/// Renames ticket `n`'s channel (staff).
pub fn rename(bot: &mut Tickets, ctx: &Context, n: u32, name: &str) {
    let Some(t) = bot.tickets.get(&n) else {
        let _ = ctx.reply_ephemeral("This ticket is gone.");
        return;
    };
    if !is_staff(bot, &ctx.member, &t.kind) {
        let _ = ctx.reply_ephemeral("Only the staff can rename tickets.");
        return;
    }
    let name = model::slug(name, 100);
    if name.is_empty() {
        let _ = ctx.reply_ephemeral("Give a name with a letter or a digit.");
        return;
    }
    let _ = match ChannelEdit::new().name(name.clone()).apply(&t.channel) {
        Ok(_) => ctx.reply_ephemeral(format!("Renamed to #{name}.")),
        Err(e) => ctx.reply_ephemeral(format!("I couldn't rename it ({}).", e.code)),
    };
}

/// An entry in the log channel, with the transcript when `file` is given. Nothing when no
/// log channel is set.
fn post_log(
    bot: &Tickets,
    title: &str,
    color: u32,
    lines: &[String],
    file: Option<(&str, &Ticket, String)>,
) {
    let Some(channel) = bot.settings.log_channel.clone() else {
        return;
    };
    let mut reply = Reply::new()
        .silent()
        .embed(text::log_entry(title, color, lines).timestamp(now()));
    if let Some((to, t, f)) = file {
        match upload(to, t, f) {
            Ok(id) => reply = reply.attachment(id),
            Err(code) => log_info!("transcript of ticket {} not uploaded: {code}", t.number),
        }
    }
    if let Err(e) = messages::send(&channel, &reply.build(), None) {
        log_info!("ticket log not written: {}", e.code);
    }
}
