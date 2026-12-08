//! Tickets: private support conversations between a member and the staff.
//!
//! Bots can't create channels or change who sees one, so a ticket is not a channel. It is a
//! direct message between the member and the bot, relayed both ways to one staff channel:
//!
//! - A member presses **Open a ticket** on a panel (`/tickets panel`), picks a category and
//!   says why. The bot opens ticket `#0001` in their direct messages and posts its card in the
//!   staff channel.
//! - What the member writes in that direct message is copied to the staff channel. A staff
//!   member answers by *replying* to the card or to a copied message; the answer is copied to
//!   the member. Other messages in the staff channel stay among the staff.
//! - Only the member (and members the staff add) and whoever can see the staff channel read a
//!   ticket. Opens, claims and closes go to a log channel, with the transcript as a text file
//!   when the ticket closes.

pub mod model;

use std::collections::{BTreeMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde::de::DeserializeOwned;
use zaun_bot::prelude::*;
use zaun_bot::types::{OptionKind, OptionValue};
use zaun_bot::{messages, storage};

use model::{Line, Relay, Settings, Side, Ticket, tag};

/// `MANAGE_COMMUNITY`: who sets tickets up.
const MANAGE_COMMUNITY: u64 = 1 << 3;
const SETTINGS_KEY: &str = "settings";
const COUNTER_KEY: &str = "counter";
const OPEN_KEY: &str = "open";
const DELIVERED: &str = "📨";
/// The longest text copied in one message.
const RELAY_MAX: usize = 3800;
const VIOLET: u32 = 0x0070_48e8;
const GREEN: u32 = 0x002f_9e44;
const ORANGE: u32 = 0x00f0_8c00;
const GRAY: u32 = 0x0086_8e96;

#[derive(Default)]
struct Tickets {
    settings: Settings,
    /// The open tickets, by number.
    open: BTreeMap<u32, Ticket>,
    me: Option<String>,
    /// Members told they have no ticket, so it is said once per start.
    told: HashSet<String>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    storage::get(key)
        .ok()
        .flatten()
        .and_then(|b| serde_json::from_slice(&b).ok())
}

fn store<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    storage::set(key, &bytes).map_err(|e| e.code)
}

/// A member's name, for transcripts (their id when the host won't say).
fn display_name(member: &str) -> String {
    zaun_bot::community::get_member(member).map_or_else(|_| member.to_owned(), |m| m.display_name)
}

fn ticket_key(n: u32) -> String {
    format!("ticket:{n}")
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut s: String = text.chars().take(max.saturating_sub(1)).collect();
    s.push('…');
    s
}

/// A message's text for copying: its words, and a note for each file (files are not copied).
fn relay_text(message: &Message) -> String {
    let mut text = message.content.trim().to_owned();
    for a in &message.attachments {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&format!("*[a file, not copied: {}]*", a.name));
    }
    cut(&text, RELAY_MAX)
}

/// The ticket's card in the staff channel.
fn card(t: &Ticket, closed: Option<&str>) -> Reply {
    let mut lines = vec![
        format!("**Opened by:** {}", mention::member(&t.opener)),
        format!("**Reason:** {}", cut(&t.reason, 1000)),
    ];
    if let Some(c) = &t.category {
        lines.insert(1, format!("**Category:** {c}"));
    }
    if !t.added.is_empty() {
        let added: Vec<String> = t.added.iter().map(|m| mention::member(m)).collect();
        lines.push(format!("**Also in it:** {}", added.join(", ")));
    }
    lines.push(match &t.claimed_by {
        Some(s) => format!("**Claimed by:** {}", mention::member(s)),
        None => "**Claimed by:** nobody yet".to_owned(),
    });
    let (title, color) = match closed {
        Some(how) => {
            lines.push(format!("**Closed:** {how}"));
            (format!("Ticket {} (closed)", tag(t.number)), GRAY)
        }
        None => (format!("Ticket {}", tag(t.number)), VIOLET),
    };
    let embed = EmbedBuilder::new()
        .title(title)
        .color(color)
        .description(lines.join("\n"))
        .footer("Reply to this card, or to a member's message, to answer them.")
        .timestamp(t.opened_at);
    let reply = Reply::new().embed(embed);
    if closed.is_some() {
        return reply;
    }
    reply.row(ActionRow::buttons([
        Button::primary(format!("claim:{}", t.number), "Claim").disabled(t.claimed_by.is_some()),
        Button::danger(format!("close:{}", t.number), "Close"),
    ]))
}

impl Tickets {
    fn save_ticket(t: &Ticket) {
        if let Err(code) = store(&ticket_key(t.number), t) {
            log_info!("ticket {} not saved: {code}", t.number);
        }
    }

    fn save_index(&self) {
        let numbers: Vec<u32> = self.open.keys().copied().collect();
        if let Err(code) = store(OPEN_KEY, &numbers) {
            log_info!("open tickets not saved: {code}");
        }
    }

    fn is_staff_channel(&self, channel: &str) -> bool {
        self.settings.staff_channel.as_deref() == Some(channel)
    }

    /// A line in the log channel, with a file when given.
    fn log(&self, title: &str, color: u32, lines: &[String], file: Option<(String, Vec<u8>)>) {
        let Some(channel) = self.settings.log_channel.clone() else {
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

    /// A direct message to each of the ticket's members but `except`; the copies made.
    fn tell_members(
        t: &Ticket,
        text: &str,
        except: Option<&str>,
    ) -> (Vec<(String, String)>, Vec<String>) {
        let mut sent = Vec::new();
        let mut failed = Vec::new();
        for m in t.members() {
            if except == Some(m.as_str()) {
                continue;
            }
            match messages::dm(&m, &Reply::new().content(text.to_owned()).build()) {
                Ok((channel, id)) => sent.push((channel, id)),
                Err(e) => {
                    log_info!("ticket {} not delivered to {m}: {}", t.number, e.code);
                    failed.push(m);
                }
            }
        }
        (sent, failed)
    }

    // ---- opening ----------------------------------------------------------------------

    fn open_form(&self, ctx: &Context) {
        if self.settings.staff_channel.is_none() {
            let _ = ctx.reply_ephemeral(
                "Tickets aren't set up yet: the staff need to pick a staff channel.",
            );
            return;
        }
        let mine = self
            .open
            .values()
            .filter(|t| t.opener == ctx.member.member_id)
            .count();
        if mine >= usize::from(self.settings.limit) {
            let _ = ctx.reply_ephemeral(format!(
                "You already have {mine} open ticket{}. Write in your direct messages with me, or \
                 close it with `/ticket close` first.",
                if mine == 1 { "" } else { "s" }
            ));
            return;
        }
        let mut modal = Modal::new("open-form", "Open a ticket");
        if !self.settings.categories.is_empty() {
            let options: Vec<(&str, &str)> = self
                .settings
                .categories
                .iter()
                .map(|c| (c.as_str(), c.as_str()))
                .collect();
            modal = modal.select("Category", Select::strings("category", &options));
        }
        modal = modal.input(
            "What do you need help with?",
            TextInput::paragraph("reason")
                .length(5, 1000)
                .placeholder("The staff read this first"),
        );
        let _ = ctx.show_modal(modal);
    }

    fn open(&mut self, ctx: &Context, form: &ModalData) {
        let Some(staff) = self.settings.staff_channel.clone() else {
            let _ = ctx.reply_ephemeral("Tickets aren't set up yet.");
            return;
        };
        let opener = ctx.member.member_id.clone();
        if self.open.values().filter(|t| t.opener == opener).count()
            >= usize::from(self.settings.limit)
        {
            let _ = ctx.reply_ephemeral("You already have an open ticket.");
            return;
        }
        let reason = form.text("reason").unwrap_or_default().trim().to_owned();
        if reason.is_empty() {
            let _ = ctx.reply_ephemeral("Say what you need help with.");
            return;
        }
        let category = form
            .components
            .iter()
            .find(|c| c.custom_id == "category")
            .and_then(|c| c.values.first().cloned().or_else(|| c.value.clone()))
            .filter(|c| self.settings.categories.contains(c));
        let number = load::<u32>(COUNTER_KEY).unwrap_or(0) + 1;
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
        let welcome = Reply::new()
            .embed(
                EmbedBuilder::new()
                    .title(format!("Ticket {} is open", tag(number)))
                    .color(VIOLET)
                    .description(format!(
                        "**Your reason:** {}\n\nWrite here: everything you send in this \
                         conversation goes to the staff, and their answers come back here. Only \
                         the staff can read it. Files are not passed on.",
                        cut(&t.reason, 1000)
                    )),
            )
            .row(ActionRow::buttons([Button::danger(
                format!("close:{number}"),
                "Close ticket",
            )]));
        if let Err(e) = messages::dm(&opener, &welcome.build()) {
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
        if let Some(role) = &self.settings.staff_role {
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
        if let Err(code) = store(COUNTER_KEY, &number) {
            log_info!("ticket counter not saved: {code}");
        }
        Self::save_ticket(&t);
        let mut log = vec![
            format!("**Opened by:** {}", mention::member(&opener)),
            format!("**Reason:** {}", cut(&t.reason, 500)),
        ];
        if let Some(c) = &t.category {
            log.push(format!("**Category:** {c}"));
        }
        self.log(
            &format!("Ticket {} opened", tag(number)),
            VIOLET,
            &log,
            None,
        );
        self.open.insert(number, t);
        self.save_index();
        let _ = ctx.reply_ephemeral(format!(
            "Opened ticket **{}**. I sent you a direct message: write there, and the staff will \
             answer there.",
            tag(number)
        ));
    }

    // ---- staff actions -------------------------------------------------------------------

    fn claim(&mut self, ctx: &Context, number: u32) {
        let staff = ctx.member.member_id.clone();
        let Some(t) = self.open.get_mut(&number) else {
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
        Self::save_ticket(&t);
        if let Some(c) = &t.card {
            let _ = messages::edit(
                &self.settings.staff_channel.clone().unwrap_or_default(),
                c,
                &card(&t, None).build(),
            );
        }
        Self::tell_members(
            &t,
            &format!(
                "Ticket {}: {} from the staff is looking after it.",
                tag(number),
                ctx.member.display_name
            ),
            None,
        );
        self.log(
            &format!("Ticket {} claimed", tag(number)),
            ORANGE,
            &[format!("**By:** {}", mention::member(&staff))],
            None,
        );
        let _ = ctx.reply_ephemeral(format!("You claimed ticket {}.", tag(number)));
    }

    /// Closes ticket `number`: tells everyone, files the transcript, forgets it.
    fn close(&mut self, ctx: &Context, number: u32, reason: Option<String>, by_staff: bool) {
        let Some(mut t) = self.open.remove(&number) else {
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
        Self::tell_members(
            &t,
            &format!(
                "Ticket {} is closed {how}. To ask something else, open a new one.",
                tag(number)
            ),
            if by_staff { None } else { Some(&who.member_id) },
        );
        if let (Some(staff), Some(c)) = (self.settings.staff_channel.clone(), &t.card) {
            let _ = messages::edit(&staff, c, &card(&t, Some(&how)).build());
        }
        let file = self.settings.log_channel.is_some().then(|| {
            (
                format!("ticket-{:04}.txt", number),
                t.transcript_text().into_bytes(),
            )
        });
        let filed = file.is_some();
        self.log(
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
        let _ = storage::delete(&ticket_key(number));
        self.save_index();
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

    fn add_or_remove(&mut self, ctx: &Context, number: u32, member: Option<Member>, add: bool) {
        let Some(member) = member else {
            let _ = ctx.reply_ephemeral("Pick a member.");
            return;
        };
        let Some(t) = self.open.get_mut(&number) else {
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
        Self::save_ticket(&t);
        if let (Some(staff), Some(c)) = (self.settings.staff_channel.clone(), &t.card) {
            let _ = messages::edit(&staff, c, &card(&t, None).build());
        }
        let _ = ctx.reply_ephemeral(answer);
    }

    /// Copies a staff member's answer to the ticket's members.
    fn staff_reply(
        &mut self,
        number: u32,
        (author, name): (&str, &str),
        text: &str,
        source: &str,
    ) -> Result<usize, String> {
        let Some(t) = self.open.get_mut(&number) else {
            return Err(format!("ticket {} is closed", tag(number)));
        };
        let body = format!("**Staff · {}:** {text}", mention::member(author));
        let (sent, failed) = Self::tell_members(t, &cut(&body, RELAY_MAX + 100), None);
        for (channel, copy) in &sent {
            t.relays.push(Relay {
                source: source.to_owned(),
                channel: channel.clone(),
                copy: copy.clone(),
            });
        }
        t.log(Line {
            at: now(),
            author: Some(author.to_owned()),
            name: name.to_owned(),
            side: Side::Staff,
            text: text.to_owned(),
            source: Some(source.to_owned()),
        });
        let t = t.clone();
        Self::save_ticket(&t);
        if sent.is_empty() && !failed.is_empty() {
            return Err("no member of the ticket could be reached by direct message (they may have closed it or turned off messages from bots)".to_owned());
        }
        Ok(sent.len())
    }

    // ---- commands ------------------------------------------------------------------------

    fn setup(&mut self, ctx: &Context, command: &CommandData) {
        let sub = command.sub_command.as_deref().unwrap_or_default();
        let mut next = self.settings.clone();
        let channel_named = |name: &str| -> Option<(String, Option<String>)> {
            let Some(OptionValue::Id(id)) = command.value(name) else {
                return None;
            };
            let label = command
                .resolved
                .channels
                .iter()
                .find(|c| &c.channel_id == id)
                .map(|c| c.name.clone());
            Some((id.clone(), label))
        };
        let answer = match sub {
            "staff-channel" => {
                let Some((id, name)) = channel_named("channel") else {
                    let _ = ctx.reply_ephemeral("Pick a channel.");
                    return;
                };
                next.staff_channel = Some(id);
                next.staff_channel_name = name;
                format!(
                    "Tickets are worked on in {}. **Make sure only your staff can see it**: \
                     everyone who can see it reads every ticket.",
                    next.staff_label()
                )
            }
            "staff-role" => match command.value("role") {
                Some(OptionValue::Id(id)) => {
                    next.staff_role = Some(id.clone());
                    format!(
                        "New tickets mention {}. (It notifies only if the role can be mentioned.)",
                        mention::role(id)
                    )
                }
                _ => {
                    next.staff_role = None;
                    "New tickets mention nobody.".to_owned()
                }
            },
            "log-channel" => match channel_named("channel") {
                Some((id, name)) => {
                    next.log_channel = Some(id);
                    next.log_channel_name = name;
                    format!(
                        "Opens, claims and closes are logged in {}, with each ticket's transcript \
                         when it closes.",
                        next.log_label()
                    )
                }
                None => {
                    next.log_channel = None;
                    next.log_channel_name = None;
                    "No log: closed tickets' transcripts are not kept.".to_owned()
                }
            },
            "limit" => {
                let n = command.int("tickets").unwrap_or(1);
                let n = u8::try_from(n).unwrap_or(1).clamp(1, model::LIMIT_MAX);
                next.limit = n;
                format!(
                    "A member may have {n} open ticket{} at a time.",
                    if n == 1 { "" } else { "s" }
                )
            }
            "categories" => {
                match model::parse_categories(command.str("list").unwrap_or_default()) {
                    Ok(list) if list.is_empty() => {
                        next.categories = list;
                        "Members won't pick a category.".to_owned()
                    }
                    Ok(list) => {
                        let shown = list.join(", ");
                        next.categories = list;
                        format!("Members pick one of: {shown}.")
                    }
                    Err(why) => {
                        let _ = ctx.reply_ephemeral(format!("I can't use that list: {why}."));
                        return;
                    }
                }
            }
            "panel" => {
                let Some((id, _)) = channel_named("channel") else {
                    let _ = ctx.reply_ephemeral("Pick a channel.");
                    return;
                };
                if next.staff_channel.is_none() {
                    let _ = ctx
                        .reply_ephemeral("Pick the staff channel first: `/tickets staff-channel`.");
                    return;
                }
                let title = command.str("title").unwrap_or("Need help?");
                let text = command.str("text").unwrap_or(
                    "Press the button to open a ticket. You talk with the staff in a direct \
                     message with me, and only the staff read it.",
                );
                let panel = Reply::new()
                    .embed(
                        EmbedBuilder::new()
                            .title(cut(title, 200))
                            .description(cut(text, 2000))
                            .color(VIOLET),
                    )
                    .row(ActionRow::buttons([Button::primary(
                        "open",
                        "Open a ticket",
                    )
                    .emoji("🎫")]));
                let _ = match messages::send(&id, &panel.build(), None) {
                    Ok(_) => ctx.reply_ephemeral("The panel is posted."),
                    Err(e) => ctx.reply_ephemeral(format!(
                        "I couldn't post there ({}): check that I can see it, send messages and embed links.",
                        e.code
                    )),
                };
                return;
            }
            "show" => {
                let role = self
                    .settings
                    .staff_role
                    .as_deref()
                    .map_or("none".to_owned(), mention::role);
                let cats = if self.settings.categories.is_empty() {
                    "none".to_owned()
                } else {
                    self.settings.categories.join(", ")
                };
                let _ = ctx.reply_ephemeral(format!(
                    "**Staff channel:** {}\n**Staff role mentioned:** {role}\n**Log channel:** {}\n\
                     **Open tickets per member:** {}\n**Categories:** {cats}\n**Open now:** {}",
                    self.settings.staff_label(),
                    self.settings.log_label(),
                    self.settings.limit,
                    self.open.len()
                ));
                return;
            }
            _ => return,
        };
        match store(SETTINGS_KEY, &next) {
            Ok(()) => {
                self.settings = next;
                let _ = ctx.reply_ephemeral(answer);
            }
            Err(code) => {
                log_info!("settings not saved: {code}");
                let _ = ctx
                    .reply_ephemeral("I couldn't save that (my storage is full or not granted).");
            }
        }
    }

    /// The ticket a `/ticket` command is about: the `number` given (staff) or the caller's.
    fn which(&self, ctx: &Context, command: &CommandData, staff: bool) -> Option<u32> {
        let given = command.int("number").and_then(|n| u32::try_from(n).ok());
        if staff {
            return given;
        }
        let mine: Vec<&Ticket> = self
            .open
            .values()
            .filter(|t| t.has_member(&ctx.member.member_id))
            .collect();
        match given {
            Some(n) => mine.iter().find(|t| t.number == n).map(|t| t.number),
            None => mine.last().map(|t| t.number),
        }
    }

    fn ticket_command(&mut self, ctx: &Context, command: &CommandData) {
        let staff = self.is_staff_channel(&ctx.channel_id);
        let sub = command.sub_command.as_deref().unwrap_or_default();
        if sub == "list" {
            let list: Vec<String> = self
                .open
                .values()
                .filter(|t| staff || t.has_member(&ctx.member.member_id))
                .map(|t| {
                    format!(
                        "**{}** {}· {} · {}",
                        tag(t.number),
                        t.category
                            .as_deref()
                            .map(|c| format!("{c} "))
                            .unwrap_or_default(),
                        mention::member(&t.opener),
                        t.claimed_by
                            .as_deref()
                            .map_or("unclaimed".to_owned(), |s| format!(
                                "claimed by {}",
                                mention::member(s)
                            ))
                    )
                })
                .collect();
            let text = if list.is_empty() {
                "No open tickets.".to_owned()
            } else {
                cut(&list.join("\n"), 3900)
            };
            let _ = ctx.reply_ephemeral(text);
            return;
        }
        let staff_only = matches!(sub, "claim" | "add" | "remove" | "reply");
        if staff_only && !staff {
            let _ = ctx.reply_ephemeral(format!(
                "Staff use this in {}.",
                self.settings.staff_label()
            ));
            return;
        }
        let Some(number) = self.which(ctx, command, staff) else {
            let text = if staff {
                "Say which ticket: `number`."
            } else {
                "You have no open ticket with that number."
            };
            let _ = ctx.reply_ephemeral(text);
            return;
        };
        match sub {
            "close" => {
                let reason = command
                    .str("reason")
                    .map(str::trim)
                    .filter(|r| !r.is_empty())
                    .map(|r| cut(r, 500));
                self.close(ctx, number, reason, staff);
            }
            "claim" => self.claim(ctx, number),
            "add" | "remove" => {
                let member = match command.value("member") {
                    Some(OptionValue::Id(id)) => command
                        .resolved
                        .members
                        .iter()
                        .find(|m| &m.member_id == id)
                        .cloned()
                        .or_else(|| zaun_bot::community::get_member(id).ok()),
                    _ => None,
                };
                self.add_or_remove(ctx, number, member, sub == "add");
            }
            "reply" => {
                let text = command.str("text").unwrap_or_default().trim().to_owned();
                if text.is_empty() {
                    let _ = ctx.reply_ephemeral("Say what to answer.");
                    return;
                }
                let source = format!("command:{}", ctx.id);
                let who = (
                    ctx.member.member_id.as_str(),
                    ctx.member.display_name.as_str(),
                );
                let answer = match self.staff_reply(number, who, &text, &source) {
                    Ok(_) => {
                        // Keep a copy in the staff channel, so the conversation reads in one place.
                        let shown = format!(
                            "**{} · Staff · {}:** {text}",
                            tag(number),
                            mention::member(&ctx.member.member_id)
                        );
                        if let Some(staff_channel) = self.settings.staff_channel.clone()
                            && let Ok(id) = messages::send(
                                &staff_channel,
                                &Reply::new().content(cut(&shown, RELAY_MAX + 100)).build(),
                                None,
                            )
                            && let Some(t) = self.open.get_mut(&number)
                        {
                            t.staff_messages.push(id);
                            let t = t.clone();
                            Self::save_ticket(&t);
                        }
                        format!("Sent to ticket {}.", tag(number))
                    }
                    Err(why) => format!("Not delivered: {why}."),
                };
                let _ = ctx.reply_ephemeral(answer);
            }
            _ => {}
        }
    }
}

impl Bot for Tickets {
    fn on_start(&mut self, _: &Config) {
        self.settings = load(SETTINGS_KEY).unwrap_or_default();
        let numbers: Vec<u32> = load(OPEN_KEY).unwrap_or_default();
        self.open = numbers
            .into_iter()
            .filter_map(|n| load::<Ticket>(&ticket_key(n)).map(|t| (n, t)))
            .collect();
    }

    fn on_ready(&mut self, _: EventContext, me: Ready) {
        self.me = Some(me.member_id);
    }

    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        let number = |required: bool| {
            let o = CommandOptionBuilder::integer("number", "The ticket's number")
                .range(1.0, 1e9)
                .autocomplete();
            if required { o.required() } else { o }
        };
        let channel =
            |what: &str| CommandOptionBuilder::new(OptionKind::Channel, "channel", what).required();
        vec![
            SlashCommand::new("tickets", "Set up tickets")
                .default_member_permissions(MANAGE_COMMUNITY)
                .sub_command(
                    SubCommand::new(
                        "staff-channel",
                        "Where the staff work on tickets (keep it private)",
                    )
                    .option(channel("The staff channel")),
                )
                .sub_command(
                    SubCommand::new(
                        "staff-role",
                        "A role to mention when a ticket opens (empty: none)",
                    )
                    .option(CommandOptionBuilder::new(
                        OptionKind::Role,
                        "role",
                        "The staff role",
                    )),
                )
                .sub_command(
                    SubCommand::new(
                        "log-channel",
                        "Log opens, claims and closes, with transcripts (empty: no log)",
                    )
                    .option(CommandOptionBuilder::new(
                        OptionKind::Channel,
                        "channel",
                        "The log channel",
                    )),
                )
                .sub_command(
                    SubCommand::new("limit", "How many open tickets a member may have").option(
                        CommandOptionBuilder::integer("tickets", "1 to 3")
                            .required()
                            .range(1.0, 3.0),
                    ),
                )
                .sub_command(
                    SubCommand::new(
                        "categories",
                        "Categories to pick from, like Support, Report, Appeal (empty: none)",
                    )
                    .option(
                        CommandOptionBuilder::string("list", "Separated by commas").length(1, 600),
                    ),
                )
                .sub_command(
                    SubCommand::new("panel", "Post the Open a ticket button in a channel")
                        .option(channel("Where members open tickets"))
                        .option(
                            CommandOptionBuilder::string("title", "The panel's title")
                                .length(1, 200),
                        )
                        .option(
                            CommandOptionBuilder::string("text", "The panel's text")
                                .length(1, 2000),
                        ),
                )
                .sub_command(SubCommand::new("show", "Show the settings"))
                .build(),
            SlashCommand::new("ticket", "Work on a ticket")
                .sub_command(
                    SubCommand::new(
                        "close",
                        "Close a ticket (yours, or any in the staff channel)",
                    )
                    .option(number(false))
                    .option(CommandOptionBuilder::string("reason", "Why").length(1, 500)),
                )
                .sub_command(
                    SubCommand::new("claim", "Staff: take a ticket on").option(number(true)),
                )
                .sub_command(
                    SubCommand::new("add", "Staff: add a member to a ticket")
                        .option(number(true))
                        .option(
                            CommandOptionBuilder::new(OptionKind::User, "member", "Who").required(),
                        ),
                )
                .sub_command(
                    SubCommand::new("remove", "Staff: take a member out of a ticket")
                        .option(number(true))
                        .option(
                            CommandOptionBuilder::new(OptionKind::User, "member", "Who").required(),
                        ),
                )
                .sub_command(
                    SubCommand::new("reply", "Staff: answer a ticket (or reply to its messages)")
                        .option(number(true))
                        .option(
                            CommandOptionBuilder::string("text", "The answer")
                                .required()
                                .length(1, 3800),
                        ),
                )
                .sub_command(SubCommand::new(
                    "list",
                    "Open tickets (yours, or all in the staff channel)",
                ))
                .build(),
        ]
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        match command.name.as_str() {
            "tickets" => self.setup(&ctx, &command),
            "ticket" => self.ticket_command(&ctx, &command),
            _ => {}
        }
    }

    fn on_autocomplete(&mut self, ctx: Context, _: CommandData) -> Vec<Choice> {
        let staff = self.is_staff_channel(&ctx.channel_id);
        self.open
            .values()
            .rev()
            .filter(|t| staff || t.has_member(&ctx.member.member_id))
            .take(25)
            .map(|t| Choice {
                name: cut(
                    &format!(
                        "{} · {}{}",
                        tag(t.number),
                        t.opener_name,
                        t.category
                            .as_deref()
                            .map(|c| format!(" · {c}"))
                            .unwrap_or_default()
                    ),
                    100,
                ),
                name_localizations: Vec::new(),
                value: ChoiceValue::Integer(i64::from(t.number)),
            })
            .collect()
    }

    fn on_component(&mut self, ctx: Context, component: ComponentData) {
        let id = component.custom_id.as_str();
        if id == "open" {
            self.open_form(&ctx);
            return;
        }
        let Some((action, n)) = id.split_once(':') else {
            return;
        };
        let Ok(number) = n.parse::<u32>() else { return };
        let staff = self.is_staff_channel(&ctx.channel_id);
        match action {
            "claim" if staff => self.claim(&ctx, number),
            "close" if staff => self.close(&ctx, number, None, true),
            "close" => {
                let mine = self
                    .open
                    .get(&number)
                    .is_some_and(|t| t.has_member(&ctx.member.member_id));
                if mine {
                    self.close(&ctx, number, None, false);
                } else {
                    let _ =
                        ctx.reply_ephemeral(format!("Ticket {} is already closed.", tag(number)));
                }
            }
            _ => {}
        }
    }

    fn on_modal(&mut self, ctx: Context, modal: ModalData) {
        if modal.custom_id == "open-form" {
            self.open(&ctx, &modal);
        }
    }

    fn on_message_create(&mut self, ctx: EventContext, message: Message, is_dm: bool) {
        if ctx.is_me(&message.author_id) {
            return;
        }
        if is_dm {
            self.member_wrote(&message);
        } else if self.is_staff_channel(&message.channel_id) {
            self.staff_wrote(&message);
        }
    }

    fn on_message_delete(&mut self, _: EventContext, _channel_id: String, message_id: String) {
        // A message its author deleted goes from the other side and the transcript too.
        for t in self.open.values_mut() {
            let copies: Vec<Relay> = t
                .relays
                .iter()
                .filter(|r| r.source == message_id)
                .cloned()
                .collect();
            let forgot = t.forget(&message_id);
            if copies.is_empty() && !forgot {
                continue;
            }
            for r in &copies {
                let _ = messages::delete(&r.channel, &r.copy);
            }
            t.relays.retain(|r| r.source != message_id);
            t.staff_messages
                .retain(|m| copies.iter().all(|r| &r.copy != m));
            Self::save_ticket(t);
        }
    }
}

impl Tickets {
    /// A member wrote in their direct message with the bot: copy it to the staff.
    fn member_wrote(&mut self, message: &Message) {
        let author = message.author_id.clone();
        let mine: Vec<Ticket> = self
            .open
            .values()
            .filter(|t| t.has_member(&author))
            .cloned()
            .collect();
        let Some(number) = model::route(&mine, message.reply_to.as_deref()) else {
            if self.told.insert(author.clone()) {
                let _ = messages::send(
                    &message.channel_id,
                    &Reply::new()
                        .content("You have no open ticket. Open one with the button the staff posted in the community.")
                        .build(),
                    None,
                );
            }
            return;
        };
        let text = relay_text(message);
        if text.is_empty() {
            return;
        }
        let Some(staff) = self.settings.staff_channel.clone() else {
            return;
        };
        let body = format!("**{} · {}:** {text}", tag(number), mention::member(&author));
        match messages::send(
            &staff,
            &Reply::new().content(cut(&body, RELAY_MAX + 100)).build(),
            None,
        ) {
            Ok(copy) => {
                if let Some(t) = self.open.get_mut(&number) {
                    t.staff_messages.push(copy.clone());
                    t.relays.push(Relay {
                        source: message.message_id.clone(),
                        channel: staff,
                        copy,
                    });
                    let name = if t.opener == author {
                        t.opener_name.clone()
                    } else {
                        display_name(&author)
                    };
                    t.log(Line {
                        at: message.created_at,
                        author: Some(author.clone()),
                        name,
                        side: Side::Member,
                        text: text.clone(),
                        source: Some(message.message_id.clone()),
                    });
                    let t = t.clone();
                    Self::save_ticket(&t);
                    // The others added to the ticket see it too.
                    let (sent, _) = Self::tell_members(&t, &body, Some(&author));
                    if let Some(t) = self.open.get_mut(&number) {
                        for (channel, copy) in sent {
                            t.relays.push(Relay {
                                source: message.message_id.clone(),
                                channel,
                                copy,
                            });
                        }
                        let t = t.clone();
                        Self::save_ticket(&t);
                    }
                }
                let _ = message.react(DELIVERED);
            }
            Err(e) => {
                log_info!("ticket message not copied to the staff: {}", e.code);
                let _ = messages::send(
                    &message.channel_id,
                    &Reply::new()
                        .content(
                            "I couldn't pass that on to the staff just now. Try again in a moment.",
                        )
                        .build(),
                    None,
                );
            }
        }
    }

    /// A staff member replied in the staff channel: if it answers a ticket, copy it over.
    fn staff_wrote(&mut self, message: &Message) {
        let Some(reply_to) = message.reply_to.as_deref() else {
            return; // staff talk among themselves
        };
        let Some(number) = self
            .open
            .values()
            .find(|t| t.owns_staff_message(reply_to))
            .map(|t| t.number)
        else {
            return;
        };
        let text = relay_text(message);
        if text.is_empty() {
            return;
        }
        let name = display_name(&message.author_id);
        match self.staff_reply(
            number,
            (&message.author_id, &name),
            &text,
            &message.message_id,
        ) {
            Ok(_) => {
                let _ = message.react(DELIVERED);
            }
            Err(why) => {
                let _ = message.reply(
                    Reply::new()
                        .content(format!("Not delivered: {why}."))
                        .silent(),
                );
            }
        }
    }
}

export_bot!(Tickets);

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket() -> Ticket {
        Ticket {
            number: 7,
            opener: "o".into(),
            opener_name: "Opener".into(),
            added: vec!["a".into()],
            category: Some("Support".into()),
            reason: "help".into(),
            opened_at: 0,
            claimed_by: None,
            card: None,
            staff_messages: Vec::new(),
            relays: Vec::new(),
            transcript: Vec::new(),
            dropped: 0,
        }
    }

    #[test]
    fn the_card_shows_the_ticket_and_its_buttons_until_closed() {
        let open = card(&ticket(), None).build();
        let e = &open.embeds[0];
        assert_eq!(e.title.as_deref(), Some("Ticket #0007"));
        let d = e.description.clone().unwrap_or_default();
        assert!(d.contains("**Category:** Support"));
        assert!(d.contains("**Also in it:** <@a>"));
        assert!(d.contains("nobody yet"));
        assert_eq!(open.components.len(), 1);
        let closed = card(&ticket(), Some("by Staff (staff)")).build();
        assert_eq!(
            closed.embeds[0].title.as_deref(),
            Some("Ticket #0007 (closed)")
        );
        assert!(closed.components.is_empty());
    }

    #[test]
    fn cut_keeps_short_text() {
        assert_eq!(cut("abc", 3), "abc");
        assert_eq!(cut("abcd", 3), "ab…");
    }
}
