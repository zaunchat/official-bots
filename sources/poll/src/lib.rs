//! Poll: `/poll` posts a question with up to ten options as buttons. Each member has one vote,
//! which it can move or take back; counts update in place. The person who asked closes it,
//! which shows the final result. Open polls are kept in the bot's storage, so they survive
//! restarts and updates; a closed poll's data is deleted.

pub mod model;

use zaun_bot::prelude::*;
use zaun_bot::storage;
use zaun_bot::types::OptionKind;

use model::{Poll, Vote};

/// Button colours: green for open polls, a quiet grey once closed.
const OPEN_COLOR: u32 = 0x2f9e44;
const CLOSED_COLOR: u32 = 0x868e96;

#[derive(Default)]
struct PollBot;

fn key(id: &str) -> String {
    format!("poll:{id}")
}

fn load(id: &str) -> Option<Poll> {
    let bytes = storage::get(&key(id)).ok()??;
    serde_json::from_slice(&bytes).ok()
}

fn save(id: &str, poll: &Poll) -> Result<(), String> {
    let bytes = serde_json::to_vec(poll).map_err(|e| e.to_string())?;
    storage::set(&key(id), &bytes).map_err(|e| e.code)
}

fn render(id: &str, poll: &Poll, closed: bool) -> Reply {
    let embed = EmbedBuilder::new()
        .title(format!("📊 {}", poll.question))
        .description(poll.lines(closed))
        .footer(poll.footer(closed))
        .color(if closed { CLOSED_COLOR } else { OPEN_COLOR });
    let mut reply = Reply::new().embed(embed);
    if closed {
        return reply;
    }
    for (row, chunk) in poll.options.chunks(5).enumerate() {
        let buttons = chunk.iter().enumerate().map(|(i, option)| {
            Button::secondary(format!("v:{id}:{}", row * 5 + i), option.clone())
        });
        reply = reply.row(ActionRow::buttons(buttons));
    }
    reply.row(ActionRow::buttons([Button::danger(
        format!("c:{id}"),
        "Close poll",
    )
    .emoji("🔒")]))
}

impl Bot for PollBot {
    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        vec![
            SlashCommand::new("poll", "Ask a question with buttons to vote on")
                .option(
                    CommandOptionBuilder::new(OptionKind::String, "question", "What to ask")
                        .required()
                        .length(1, 200),
                )
                .option(
                    CommandOptionBuilder::new(
                        OptionKind::String,
                        "options",
                        "Up to 10 choices separated by commas (Yes and No if you leave it empty)",
                    )
                    .length(1, 600),
                )
                .build(),
        ]
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        if command.name != "poll" {
            return;
        }
        let question = command.str("question").unwrap_or("").trim();
        if question.is_empty() {
            let _ =
                ctx.reply_ephemeral("Ask a question, like /poll question: Where should we eat?");
            return;
        }
        let options = match model::parse_options(command.str("options").unwrap_or("")) {
            Ok(options) => options,
            Err(why) => {
                let _ = ctx.reply_ephemeral(format!("I can't start that poll: {why}."));
                return;
            }
        };
        let poll = Poll {
            question: question.to_owned(),
            options,
            author: ctx.member.member_id.clone(),
            author_name: ctx.member.display_name.clone(),
            votes: Default::default(),
        };
        // The interaction id is unique, so it names the poll in storage and in button ids.
        let id = ctx.id.clone();
        if let Err(code) = save(&id, &poll) {
            log_info!("poll {id} not saved: {code}");
            let _ = ctx.reply_ephemeral("I can't save a new poll right now (my storage is full or not granted). Ask the community owner.");
            return;
        }
        let _ = ctx.reply(render(&id, &poll, false));
    }

    fn on_component(&mut self, ctx: Context, component: ComponentData) {
        let id = &component.custom_id;
        if let Some(poll_id) = id.strip_prefix("c:") {
            let Some(poll) = load(poll_id) else {
                let _ = ctx.reply_ephemeral("This poll is already closed.");
                return;
            };
            if poll.author != ctx.member.member_id {
                let _ = ctx.reply_ephemeral("Only the person who asked can close this poll.");
                return;
            }
            let _ = storage::delete(&key(poll_id));
            let _ = ctx.update_message(render(poll_id, &poll, true));
            return;
        }
        let Some((poll_id, index)) = id.strip_prefix("v:").and_then(|r| r.rsplit_once(':')) else {
            return;
        };
        let Ok(index) = index.parse::<usize>() else {
            return;
        };
        let Some(mut poll) = load(poll_id) else {
            let _ = ctx.reply_ephemeral("This poll is closed.");
            return;
        };
        let Some(vote) = poll.vote(&ctx.member.member_id, index) else {
            return;
        };
        if save(poll_id, &poll).is_err() {
            let _ = ctx.reply_ephemeral("I couldn't record your vote. Try again in a moment.");
            return;
        }
        if ctx.update_message(render(poll_id, &poll, false)).is_err() {
            let note = match vote {
                Vote::Withdrawn => "Your vote was taken back.",
                Vote::Cast | Vote::Changed => "Your vote is in.",
            };
            let _ = ctx.reply_ephemeral(note);
        }
    }
}

export_bot!(PollBot);
