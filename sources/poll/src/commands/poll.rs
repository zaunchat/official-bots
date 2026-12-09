//! `/poll question options`: posts the question with a button per option and a button to
//! close it. Options are separated by commas (or `|`, `;`); none means Yes and No. A poll the
//! bot can't read or save is explained only to whoever asked.

use zaun_bot::prelude::*;
use zaun_bot::types::OptionKind;

use crate::model::{self, Poll};
use crate::{render, store};

pub const NAME: &str = "poll";

pub fn definition() -> ApplicationCommand {
    SlashCommand::new(NAME, "Ask a question with buttons to vote on")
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
        .build()
}

pub fn run(ctx: &Context, command: &CommandData) {
    let question = command.str("question").unwrap_or("").trim();
    if question.is_empty() {
        let _ = ctx.reply_ephemeral("Ask a question, like /poll question: Where should we eat?");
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
    if let Err(code) = store::save(&id, &poll) {
        log_info!("poll {id} not saved: {code}");
        let _ = ctx.reply_ephemeral("I can't save a new poll right now (my storage is full or not granted). Ask the community owner.");
        return;
    }
    let _ = ctx.reply(render::poll(&id, &poll, false));
}
