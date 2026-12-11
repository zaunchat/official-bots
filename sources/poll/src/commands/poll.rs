//! `/poll question options`: posts the question with a button per option and a button to
//! close it. Options are separated by commas (or `|`, `;`); none means Yes and No. A poll the
//! bot can't read or save is explained only to whoever asked.

use zaun_bot::framework::ensure;
use zaun_bot::prelude::*;

use crate::model::{self, Poll};
use crate::{PollBot, render, store};

pub const NAME: &str = "poll";

pub fn definition() -> CreateCommand {
    CreateCommand::new(NAME, "Ask a question with buttons to vote on")
        .option(
            CreateCommandOption::string("question", "What to ask")
                .required()
                .length(1, 200),
        )
        .option(
            CreateCommandOption::string(
                "options",
                "Up to 10 choices separated by commas (Yes and No if you leave it empty)",
            )
            .length(1, 600),
        )
}

pub fn run(_: &mut PollBot, _: &Context, cmd: &CommandInteraction) -> Result {
    let question = cmd.option("question").string().unwrap_or("").trim();
    ensure(
        !question.is_empty(),
        "Ask a question, like /poll question: Where should we eat?",
    )?;
    let options = model::parse_options(cmd.option("options").string().unwrap_or(""))
        .map_err(|why| format!("I can't start that poll: {why}."))?;
    let poll = Poll {
        question: question.to_owned(),
        options,
        author: cmd.member().member_id.clone(),
        author_name: cmd.member().display_name.clone(),
        votes: Default::default(),
    };
    // The interaction id is unique, so it names the poll in storage and in button ids.
    let id = cmd.id().to_owned();
    if let Err(code) = store::save(&id, &poll) {
        log_info!("poll {id} not saved: {code}");
        return Err(
            "I can't save a new poll right now (my storage is full or not granted). \
                    Ask the community owner."
                .into(),
        );
    }
    let _ = cmd.reply(render::poll(&id, &poll, false));
    Ok(())
}
