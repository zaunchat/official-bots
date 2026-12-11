//! `/tickets`: sets tickets up. `setup` makes (or takes) a category for a kind of ticket and
//! names its staff role and the log channel; `type` adds or changes kinds of tickets (one
//! panel button each); `staff-role`, `log-channel`, `naming`, `limit` and `dm-transcript`
//! change one setting; `panel` posts the buttons members open tickets with; `show` shows it
//! all. Offered to members who can manage the community (`default_member_permissions`); the
//! answers are shown only to whoever asked.

use zaun_bot::channel_admin::{NewChannel, PermissionOverride, channels};
use zaun_bot::prelude::*;
use zaun_bot::text::truncate;
use zaun_bot::{ChannelHandle, InteractionContext};

use crate::model::{self, Naming, Settings, Status};
use crate::text;
use crate::{Tickets, store};

pub const NAME: &str = "tickets";

fn channel_opt(name: &str, what: &str) -> CreateCommandOption {
    CreateCommandOption::channel(name, what)
}

fn role_opt(name: &str, what: &str) -> CreateCommandOption {
    CreateCommandOption::role(name, what)
}

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Set up tickets")
        // Who sets tickets up.
        .default_member_permissions(Permissions::MANAGE_COMMUNITY.bits())
        .sub_command(
            CreateSubCommand::new("setup", "Make or pick the category ticket channels go in")
                .option(
                    CreateCommandOption::string("type", "The kind of ticket (default: Support)")
                        .length(1, 40),
                )
                .option(channel_opt(
                    "category",
                    "An existing category (empty: I make one)",
                ))
                .option(role_opt("staff-role", "Who works on these tickets"))
                .option(channel_opt(
                    "log-channel",
                    "Where opens, closes and transcripts go",
                )),
        )
        .sub_command(
            CreateSubCommand::new("type", "Add or change a kind of ticket (a panel button)")
                .option(
                    CreateCommandOption::string("name", "Support, Report, Appeal...")
                        .required()
                        .length(1, 40),
                )
                .option(channel_opt("category", "The category its channels go in"))
                .option(role_opt("staff-role", "Who works on them")),
        )
        .sub_command(
            CreateSubCommand::new("type-remove", "Remove a kind of ticket").option(
                CreateCommandOption::string("name", "The kind")
                    .required()
                    .autocomplete(),
            ),
        )
        .sub_command(
            CreateSubCommand::new("staff-role", "Staff for every kind of ticket (empty: none)")
                .option(role_opt("role", "The role")),
        )
        .sub_command(
            CreateSubCommand::new(
                "log-channel",
                "Where opens, closes and transcripts go (empty: none)",
            )
            .option(channel_opt("channel", "The log channel")),
        )
        .sub_command(
            CreateSubCommand::new("naming", "How ticket channels are named").option(
                CreateCommandOption::string("scheme", "ticket-0042 or ticket-<name>")
                    .required()
                    .choice("ticket-0042", "number")
                    .choice("ticket-<name>", "name"),
            ),
        )
        .sub_command(
            CreateSubCommand::new("limit", "Open tickets of one kind per member").option(
                CreateCommandOption::integer("tickets", "1 to 5")
                    .required()
                    .range(1.0, 5.0),
            ),
        )
        .sub_command(
            CreateSubCommand::new("dm-transcript", "Also send the opener the transcript")
                .option(CreateCommandOption::boolean("send", "Yes or no").required()),
        )
        .sub_command(
            CreateSubCommand::new("panel", "Post the buttons members open tickets with")
                .option(channel_opt("channel", "Where (empty: here)"))
                .option(CreateCommandOption::string("title", "The panel's title").length(1, 200))
                .option(
                    CreateCommandOption::string("description", "The panel's text").length(1, 2000),
                )
                .option(
                    CreateCommandOption::string("button-label", "With one kind: its button")
                        .length(1, 80),
                ),
        )
        .sub_command(CreateSubCommand::new("show", "Show the settings"))
}

/// A channel or role option's id.
fn id_of(command: &CommandInteraction, name: &str) -> Option<String> {
    command.option(name).id().ok().map(str::to_owned)
}

/// A string option's text.
fn text_of<'a>(command: &'a CommandInteraction, name: &'a str) -> Option<&'a str> {
    command.option(name).string().ok()
}

/// The settings as they will be: only those who manage the community reach this command (the
/// host checks), so whoever uses it is staff on every ticket from now on.
fn next_settings(bot: &Tickets, ctx: &InteractionContext) -> Settings {
    let mut next = bot.settings.clone();
    next.remember_admin(&ctx.member.member_id);
    next
}

/// The sub-commands that change one setting.
pub fn run(bot: &mut Tickets, _: &Context, command: &CommandInteraction) -> Result {
    let ctx = command.context();
    let mut next = next_settings(bot, ctx);
    let answer = match command.sub_command().unwrap_or_default() {
        "type" => {
            let name = text_of(command, "name").unwrap_or_default();
            match next.set_type(
                name,
                id_of(command, "category"),
                id_of(command, "staff-role"),
            ) {
                Ok(t) if t.category.is_none() => format!(
                    "**{}** is set. Give it a category (`/tickets setup type:{}`) before \
                     posting a panel: without one, I set every permission on each channel.",
                    t.name, t.name
                ),
                Ok(t) => format!("**{}** is set. Post a panel with `/tickets panel`.", t.name),
                Err(why) => format!("I can't use that: {why}."),
            }
        }
        "type-remove" => {
            let key = model::slug(text_of(command, "name").unwrap_or_default(), 20);
            let before = next.types.len();
            next.types
                .retain(|t| t.key != key && t.name != text_of(command, "name").unwrap_or_default());
            if next.types.len() == before {
                "There is no such kind of ticket.".to_owned()
            } else {
                "Removed. Its open tickets stay; post a new panel so its button goes.".to_owned()
            }
        }
        "staff-role" => {
            next.staff_role = id_of(command, "role");
            next.staff_role.as_deref().map_or_else(
                || "Only each kind's own staff role works on tickets now.".to_owned(),
                |r| format!("{} works on every kind of ticket.", mention::role(r)),
            )
        }
        "log-channel" => {
            next.log_channel = id_of(command, "channel");
            next.log_channel.as_deref().map_or_else(
                || "No log: transcripts are kept nowhere.".to_owned(),
                |c| {
                    format!(
                        "Opens, closes and transcripts go to {}.",
                        mention::channel(c)
                    )
                },
            )
        }
        "naming" => {
            next.naming = if text_of(command, "scheme") == Some("name") {
                Naming::Name
            } else {
                Naming::Number
            };
            format!(
                "New ticket channels are named like `{}`.",
                next.channel_name(42, "alice")
            )
        }
        "limit" => {
            let n = u8::try_from(command.option("tickets").integer().unwrap_or(1))
                .unwrap_or(1)
                .clamp(1, model::LIMIT_MAX);
            next.limit = n;
            format!(
                "A member may have {n} open ticket{} of each kind.",
                if n == 1 { "" } else { "s" }
            )
        }
        "dm-transcript" => {
            next.dm_transcript = command.option("send").boolean().unwrap_or(false);
            if next.dm_transcript {
                "Openers get the transcript by direct message when their ticket is deleted.".into()
            } else {
                "Openers don't get the transcript.".into()
            }
        }
        _ => return Ok(()),
    };
    finish(bot, ctx, next, answer, false);
    Ok(())
}

/// `/tickets show`: the settings and how many tickets there are.
pub fn show(bot: &mut Tickets, _: &Context, command: &CommandInteraction) -> Result {
    let open = bot
        .tickets
        .values()
        .filter(|t| t.status == Status::Open)
        .count();
    let _ = command.reply(
        CreateReply::from(text::settings(
            &bot.settings,
            open,
            bot.tickets.len() - open,
        ))
        .ephemeral(true),
    );
    Ok(())
}

/// Saves the settings and answers.
fn finish(
    bot: &mut Tickets,
    ctx: &InteractionContext,
    next: Settings,
    answer: String,
    deferred: bool,
) {
    let answer = match store::save(store::CONFIG, &next) {
        Ok(()) => {
            bot.settings = next;
            answer
        }
        Err(code) => {
            log_info!("settings not saved: {code}");
            "I couldn't save that (my storage is full or not granted).".to_owned()
        }
    };
    crate::tickets::answer(ctx, deferred, answer);
}

/// `/tickets setup`: the type (Support by default), its category (made when none is given:
/// `@everyone` kept out, the bot and the staff role let in), its staff role, the log channel.
/// Making a category takes a few seconds: the member sees "thinking" meanwhile.
pub fn setup(bot: &mut Tickets, _: &Context, command: &CommandInteraction) -> Result {
    let ctx = command.context();
    let mut next = next_settings(bot, ctx);
    let _ = command.defer_ephemeral();
    let said = set_up(bot, &mut next, command);
    finish(bot, ctx, next, said, true);
    Ok(())
}

/// What `/tickets setup` changes in `next`, and its answer.
fn set_up(bot: &Tickets, next: &mut Settings, command: &CommandInteraction) -> String {
    let Some(me) = bot.me.clone() else {
        return "I'm still starting. Try again in a moment.".into();
    };
    let name = text_of(command, "type").unwrap_or("Support");
    let role = id_of(command, "staff-role");
    let given = id_of(command, "category");
    if let Some(log) = id_of(command, "log-channel") {
        next.log_channel = Some(log);
    }
    let key = match next.set_type(name, None, role.clone()) {
        Ok(t) => t.key.clone(),
        Err(why) => return format!("I can't use that: {why}."),
    };
    let staff = next.staff_roles(&key);
    let mut notes = Vec::new();
    let category = match given {
        Some(cat) => {
            check_category(&cat, &me, &mut notes);
            cat
        }
        None => match make_category(name, &me, &staff, &mut notes) {
            Ok(cat) => cat,
            Err(why) => return why,
        },
    };
    let _ = next.set_type(name, Some(category.clone()), None);
    let mut out = format!(
        "**{name}** tickets go in {}. Post the panel with `/tickets panel`.",
        mention::channel(&category)
    );
    for n in notes {
        out.push_str("\n- ");
        out.push_str(&n);
    }
    out
}

/// Makes a category for tickets: `@everyone` kept out, the bot and `staff` let in. When the
/// host refuses the staff override (a role at or above the bot's), the category is made
/// without it and `notes` says what to do.
fn make_category(
    name: &str,
    me: &str,
    staff: &[String],
    notes: &mut Vec<String>,
) -> Result<String, String> {
    let title = truncate(&format!("{name} tickets"), 100);
    let make = |staff: &[String]| {
        NewChannel::category(title.clone())
            .overrides(model::category_overrides(me, staff))
            .create()
    };
    match make(staff) {
        Ok(c) => Ok(c.channel_id),
        Err(e) if e.code == "FORBIDDEN" && !staff.is_empty() => match make(&[]) {
            Ok(c) => {
                let roles: Vec<String> = staff.iter().map(|r| mention::role(r)).collect();
                notes.push(format!(
                    "I couldn't let {} into it myself (Zaun lets me set permissions only for \
                     roles below mine). Give them View Channel on {} in the channel settings.",
                    roles.join(", "),
                    mention::channel(&c.channel_id)
                ));
                Ok(c.channel_id)
            }
            Err(e) => Err(no_category(&e)),
        },
        Err(e) => Err(no_category(&e)),
    }
}

fn no_category(e: &HostError) -> String {
    log_info!("category not made: {} {:?}", e.code, e.detail);
    format!(
        "I couldn't make the category ({}). I need Manage Channels and Manage Roles: the owner \
         grants them in Community settings → Bots.",
        e.code
    )
}

/// Checks a category the staff picked: the bot must see it and `@everyone` should be kept
/// out. What is wrong goes to `notes`.
fn check_category(cat: &str, me: &str, notes: &mut Vec<String>) {
    // The bot lets itself in; refused when it can't see the category at all.
    let mine = [PermissionOverride::member(me, model::CATEGORY_BOT, 0)];
    if let Err(e) = channels::set_overrides(cat, &mine, &[]) {
        log_info!("category {cat}: the bot did not let itself in: {}", e.code);
    }
    match channels::overrides(cat) {
        Ok(list) if model::keeps_everyone_out(&list) => {}
        Ok(_) => notes.push(format!(
            "{} lets everyone in: deny View Channel to @everyone there, or every member sees \
             every ticket.",
            mention::channel(cat)
        )),
        Err(_) => notes.push(format!(
            "I can't see {}: let my role in (View Channel, Send Messages, Manage Channels, \
             Manage Roles) in its settings.",
            mention::channel(cat)
        )),
    }
}

/// `/tickets panel`: posts the buttons in a channel (here by default).
pub fn panel(bot: &mut Tickets, _: &Context, command: &CommandInteraction) -> Result {
    let settings = &bot.settings;
    if settings.types.is_empty() {
        return Err("Set tickets up first: `/tickets setup`.".into());
    }
    let channel = id_of(command, "channel").unwrap_or_else(|| command.channel_id().to_owned());
    let title = text_of(command, "title").unwrap_or("Need help?");
    let body = text_of(command, "description").unwrap_or(
        "Press a button to open a ticket: a private channel where you talk with the staff.",
    );
    let panel = text::panel(
        title,
        body,
        text_of(command, "button-label"),
        &settings.types,
    );
    let answer = match ChannelHandle::new(channel.as_str()).send(panel) {
        Ok(_) => format!("The panel is posted in {}.", mention::channel(&channel)),
        Err(e) => format!(
            "I couldn't post there ({}): check that I can see it, send messages and embed links.",
            e.code
        ),
    };
    let _ = command.reply(CreateReply::from(answer).ephemeral(true));
    Ok(())
}

/// Suggestions for `type-remove`'s `name`.
pub fn autocomplete(bot: &mut Tickets, _: &Context, _: &AutocompleteInteraction) -> Vec<Choice> {
    bot.settings
        .types
        .iter()
        .map(|t| text_choice(t.name.clone(), t.name.clone()))
        .collect()
}
