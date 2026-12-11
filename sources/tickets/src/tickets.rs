//! What happens to a ticket, with the host: it is opened (its own channel), claimed, closed,
//! reopened, its members change, it is renamed, its transcript is filed, and its channel is
//! deleted. The commands and the buttons both come here, so a ticket closed with
//! `/ticket close` and one closed with its button go the same way. So each takes the
//! interaction's [`InteractionContext`] (`cmd.context()`, `click.context()`), which a command,
//! a button and a form share, and answers through it.
//!
//! Who sees a ticket is the channel's permission overrides: in a category, the category's
//! (`@everyone` kept out, the staff and the bot let in) plus one for each of its members;
//! without one, the bot sets all of them on the channel.

use zaun_bot::channel_admin::{ChannelEdit, NewChannel, OverrideTarget, channels};
use zaun_bot::framework::ensure;
use zaun_bot::prelude::*;
use zaun_bot::raw::{dms, messages, timers};
use zaun_bot::text::color::{GRAY, GREEN, ORANGE, RED, VIOLET};
use zaun_bot::text::truncate as cut;
use zaun_bot::time::now_ms as now;
use zaun_bot::{ChannelHandle, InteractionContext};

use crate::model::{self, Status, Ticket, tag};
use crate::{Tickets, store, text, transcript};

/// How long a deleted ticket's channel stays, so its members see why it goes.
pub const DELETE_AFTER_MS: u64 = 5_000;
/// The timer that deletes ticket `n`'s channel.
pub const DELETE_TAG: &str = "delete:";
/// `ADMINISTRATOR` or `MANAGE_CHANNELS`: members whose roles give either are staff everywhere.
const MANAGER: Permissions = Permissions::ADMINISTRATOR.union(Permissions::MANAGE_CHANNELS);

/// Answers the member, after a [`InteractionContext::defer`] when there was one.
pub fn answer(ctx: &InteractionContext, deferred: bool, text: impl Into<String>) {
    let text = text.into();
    let _ = if deferred {
        ctx.edit_original(CreateReply::new().content(text))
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
    // Only the roles the member holds count (not `@everyone`'s bits), so this stays the bot's
    // own check rather than `Permissions::from_roles`, which would add them.
    Community::new().roles().fetch_all().is_ok_and(|all| {
        all.iter().any(|r| {
            roles.contains(&r.role_id) && Permissions::from_bits(r.permissions).intersects(MANAGER)
        })
    })
}

/// Ticket `n`, as it is now.
fn get(bot: &Tickets, n: u32) -> Result<Ticket, &'static str> {
    bot.tickets.get(&n).cloned().ok_or("This ticket is gone.")
}

/// The ticket whose channel the interaction came from.
pub fn here(bot: &Tickets, ctx: &InteractionContext) -> Option<u32> {
    bot.by_channel(&ctx.channel_id)
}

/// Opens a ticket of type `kind` for the member who asked: its channel, its overrides, the
/// welcome message, the log. The interaction was deferred (ephemeral).
pub fn open(bot: &mut Tickets, ctx: &InteractionContext, kind: &str, reason: String) {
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
            .map(|t| mention::channel(&t.channel))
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
        None => new.overrides(model::private_overrides(&me, &staff)),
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
                if e.code == "FORBIDDEN" && e.detail.as_deref() == Some("hierarchy") {
                    "I couldn't make your ticket's channel: the role hierarchy blocked a \
                     permission override. Move my highest role above the ticket staff roles. \
                     Administrator permission does not bypass role hierarchy."
                        .into()
                } else {
                    format!(
                        "I couldn't make your ticket's channel ({}). Tell the staff: I need Manage \
                 Channels and Manage Roles, and to see the tickets category.",
                        e.code
                    )
                },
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
    // The owner already has access and no bot may edit their permission overrides.
    // Other openers are added only after the private channel exists, in either mode.
    let let_in = is_owner(&opener)
        || channels::set_overrides(&channel, &[model::member_override(&opener, true)], &[])
            .map_err(|e| log_info!("ticket {number}: opener not let in: {}", e.code))
            .is_ok();
    match ChannelHandle::new(channel.as_str()).send(text::welcome(&t, &t_kind.name, &staff)) {
        Ok(id) => t.welcome = Some(id),
        Err(e) => log_info!("ticket {number}: welcome not posted: {}", e.code),
    }
    if !let_in {
        let _ = ChannelHandle::new(channel.as_str()).send(text::notice(
            ORANGE,
            format!(
                "I couldn't give {} access to this channel: Zaun lets me change only members below \
             my role. Staff: move the Tickets role above their roles, then `/ticket add` them.",
                mention::member(&opener)
            ),
        ));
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
            format!("**Channel:** {}", mention::channel(&channel)),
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
        format!("Your ticket is open: {}.{note}", mention::channel(&channel)),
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
pub fn claim(bot: &mut Tickets, ctx: &InteractionContext, n: u32) -> Result {
    let mut t = get(bot, n)?;
    ensure(
        is_staff(bot, &ctx.member, &t.kind),
        "Only the staff can claim tickets.",
    )?;
    t.claim(&ctx.member.member_id)?;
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
    Ok(())
}

/// Who may close ticket `t`: the staff, and its members.
fn may_close(bot: &Tickets, member: &Member, t: &Ticket) -> bool {
    t.has_member(&member.member_id) || is_staff(bot, member, &t.kind)
}

/// Asks the member who pressed Close to confirm.
pub fn ask_close(bot: &Tickets, ctx: &InteractionContext, n: u32) -> Result {
    let t = get(bot, n)?;
    ensure(t.status == Status::Open, "This ticket is already closed.")?;
    ensure(
        may_close(bot, &ctx.member, &t),
        "Only the staff and the ticket's members can close it.",
    )?;
    let _ = ctx.reply_ephemeral(text::confirm_close(n));
    Ok(())
}

/// Closes ticket `n`: its members keep reading but no longer write, the channel is renamed
/// `closed-0042`, and the staff get Reopen, Transcript and Delete.
pub fn close(
    bot: &mut Tickets,
    ctx: &InteractionContext,
    n: u32,
    reason: Option<String>,
) -> Result {
    let mut t = get(bot, n)?;
    ensure(
        may_close(bot, &ctx.member, &t),
        "Only the staff and the ticket's members can close it.",
    )?;
    t.close(&ctx.member.member_id, reason, now())?;
    let _ = ctx.defer(true);
    set_member_overrides(&t);
    if let Err(e) = ChannelEdit::new()
        .name(model::closed_name(n))
        .apply(&t.channel)
    {
        log_info!("ticket {n}: not renamed: {}", e.code);
    }
    let _ = ChannelHandle::new(t.channel.as_str()).send(text::closed(&t));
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
    Ok(())
}

/// The owner bypasses channel overrides and cannot be an override target of a bot.
fn is_owner(member: &str) -> bool {
    Community::new().info().is_ok_and(|c| c.owner_id == member)
}

/// Sets each member's override for the ticket's state. Failures are logged.
fn set_member_overrides(t: &Ticket) {
    for o in t.member_overrides() {
        if matches!(&o.target, OverrideTarget::Member(id) if is_owner(id)) {
            continue;
        }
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
pub fn reopen(bot: &mut Tickets, ctx: &InteractionContext, n: u32) -> Result {
    let mut t = get(bot, n)?;
    ensure(
        is_staff(bot, &ctx.member, &t.kind),
        "Only the staff can reopen tickets.",
    )?;
    t.reopen()?;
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
    Ok(())
}

/// Files ticket `n`'s transcript in the log channel now (staff), or here without one.
pub fn file_transcript(bot: &Tickets, ctx: &InteractionContext, n: u32) -> Result {
    let t = get(bot, n)?;
    ensure(
        is_staff(bot, &ctx.member, &t.kind),
        "Only the staff can save a transcript.",
    )?;
    let _ = ctx.defer(true);
    let file = build_transcript(bot, &t);
    let target = bot
        .settings
        .log_channel
        .clone()
        .unwrap_or_else(|| t.channel.clone());
    let saved = upload(&target, &t, file).and_then(|id| {
        let body = CreateMessage::new()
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
        ChannelHandle::new(target.as_str())
            .send(body)
            .map_err(|e| e.code)
    });
    match saved {
        Ok(_) => answer(
            ctx,
            true,
            format!("The transcript is in {}.", mention::channel(&target)),
        ),
        Err(code) => answer(
            ctx,
            true,
            format!("I couldn't post the transcript ({code})."),
        ),
    }
    Ok(())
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
    let history = ChannelHandle::new(t.channel.as_str()).messages();
    while let Ok(page) = history.history(before, 100) {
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
        let n = Community::new().members().fetch(id).map_or_else(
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
pub fn delete(bot: &mut Tickets, ctx: &InteractionContext, n: u32) -> Result {
    let mut t = get(bot, n)?;
    ensure(
        is_staff(bot, &ctx.member, &t.kind),
        "Only the staff can delete tickets.",
    )?;
    t.delete()?;
    timers::after(DELETE_AFTER_MS, &format!("{DELETE_TAG}{n}"))
        .map_err(|e| format!("I couldn't start the deletion ({}).", e.code))?;
    let _ = ctx.reply(text::notice(
        RED,
        format!(
            "⛔ {} is deleting this ticket. The channel goes in {} seconds.",
            mention::member(&ctx.member.member_id),
            DELETE_AFTER_MS / 1000
        ),
    ));
    bot.save(t);
    Ok(())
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
    match ChannelHandle::new(t.channel.as_str()).delete() {
        Ok(()) => {}
        Err(e) if e.code == "NOT_FOUND" => {}
        Err(e) => {
            log_info!("ticket {n}: channel not deleted: {}", e.code);
            let _ = ChannelHandle::new(t.channel.as_str()).send(text::notice(
                RED,
                format!(
                    "I couldn't delete this channel ({}): I need Manage Channels here.",
                    e.code
                ),
            ));
        }
    }
    bot.tickets.remove(&n);
    store::forget_ticket(n, &bot.tickets);
}

/// The transcript, by direct message to the opener. Failures are logged.
fn send_to_opener(t: &Ticket, file: String) {
    let Ok(dm) = dms::open(&t.opener) else {
        log_info!("ticket {}: no direct message with the opener", t.number);
        return;
    };
    let body = upload(&dm.channel_id, t, file).map(|id| {
        CreateMessage::new()
            .content(format!("The transcript of your ticket {}.", tag(t.number)))
            .attachment(id)
    });
    match body {
        Ok(b) => {
            let _ = ChannelHandle::new(dm.channel_id).send(b);
        }
        Err(code) => log_info!(
            "ticket {}: transcript not sent to the opener: {code}",
            t.number
        ),
    }
}

/// Adds `member` to ticket `n` (`add`), or takes them out (staff).
pub fn add_or_remove(
    bot: &mut Tickets,
    ctx: &InteractionContext,
    n: u32,
    member: &Member,
    add: bool,
) -> Result {
    let mut t = get(bot, n)?;
    ensure(
        is_staff(bot, &ctx.member, &t.kind),
        "Only the staff can add or remove members.",
    )?;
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
            Ok(())
        }
        Err(why) => Err(why.into()),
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
pub fn rename(bot: &mut Tickets, ctx: &InteractionContext, n: u32, name: &str) -> Result {
    let t = get(bot, n)?;
    ensure(
        is_staff(bot, &ctx.member, &t.kind),
        "Only the staff can rename tickets.",
    )?;
    let name = model::slug(name, 100);
    ensure(!name.is_empty(), "Give a name with a letter or a digit.")?;
    ChannelEdit::new()
        .name(name.clone())
        .apply(&t.channel)
        .map_err(|e| format!("I couldn't rename it ({}).", e.code))?;
    let _ = ctx.reply_ephemeral(format!("Renamed to #{name}."));
    Ok(())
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
    let mut reply = CreateMessage::new()
        .silent()
        .embed(text::log_entry(title, color, lines).timestamp(now()));
    if let Some((to, t, f)) = file {
        match upload(to, t, f) {
            Ok(id) => reply = reply.attachment(id),
            Err(code) => log_info!("transcript of ticket {} not uploaded: {code}", t.number),
        }
    }
    if let Err(e) = ChannelHandle::new(channel).send(reply) {
        log_info!("ticket log not written: {}", e.code);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use zaun_bot::testing;
    use zaun_bot::types::Channel;

    use super::*;

    const CATEGORY: &str = "CAT";

    fn member() -> Member {
        Member {
            member_id: "M".to_owned(),
            display_name: "Sam".to_owned(),
            role_ids: vec![],
            joined_at: 0,
            bot_id: None,
            voice_channel: None,
            status_text: None,
            status_emoji: None,
        }
    }

    fn ctx() -> InteractionContext {
        InteractionContext {
            id: "I".to_owned(),
            bot_id: "BOT".to_owned(),
            channel_id: "PANEL".to_owned(),
            member: member(),
            app_permissions: 0,
            locale: None,
            message: None,
            created_at: 0,
        }
    }

    fn channel(id: &str) -> Channel {
        Channel {
            channel_id: id.to_owned(),
            name: "ticket-0001".to_owned(),
            kind: "text".to_owned(),
            topic: None,
            parent_id: Some(CATEGORY.to_owned()),
            position: 0,
            participants: vec![],
            retention: None,
        }
    }

    fn bot() -> Tickets {
        let mut bot = Tickets {
            me: Some("ME".to_owned()),
            ..Tickets::default()
        };
        bot.settings
            .set_type("Support", Some(CATEGORY.to_owned()), None)
            .unwrap();
        bot
    }

    /// Opening a ticket makes one channel in the type's category, lets the opener in with
    /// their own override, posts the welcome there and answers the deferred interaction.
    /// A second open of the same type by the same member (limit 1) makes no channel.
    #[test]
    fn one_private_channel_per_ticket() {
        testing::reset();
        testing::answer("channels.create", Ok::<_, HostError>(channel("T1")));
        let mut bot = bot();
        open(&mut bot, &ctx(), "support", "My order is late".to_owned());
        let calls = testing::calls();
        let names: Vec<&str> = calls.iter().map(|c| c.name).collect();
        assert_eq!(names.iter().filter(|n| **n == "channels.create").count(), 1);
        let create = calls.iter().find(|c| c.name == "channels.create").unwrap();
        assert!(create.args[0].contains("\"CAT\""), "{}", create.args[0]);
        let let_in = calls
            .iter()
            .find(|c| c.name == "channels.set_overrides")
            .unwrap();
        assert_eq!(let_in.args[0], "\"T1\"");
        assert!(let_in.args[1].contains("Member(\"M\")"));
        let welcome = calls.iter().find(|c| c.name == "messages.send").unwrap();
        assert_eq!(welcome.args[0], "\"T1\"");
        let answer = calls
            .iter()
            .find(|c| c.name == "interactions.edit_original")
            .unwrap();
        assert!(answer.args[1].contains("Your ticket is open"));
        assert_eq!(bot.tickets.len(), 1);
        assert_eq!(
            bot.by_channel("T1"),
            Some(bot.tickets.keys().copied().next().unwrap())
        );

        open(&mut bot, &ctx(), "support", "Again".to_owned());
        let again = testing::calls();
        assert!(again.iter().all(|c| c.name != "channels.create"));
        let refused = again
            .iter()
            .find(|c| c.name == "interactions.edit_original")
            .unwrap();
        assert!(refused.args[1].contains("You already have an open Support ticket"));
        assert_eq!(bot.tickets.len(), 1);
    }
}
