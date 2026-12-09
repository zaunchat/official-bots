//! The slash commands. Each file holds one command: its definition (`definition`), what it
//! does (`run`) and, for the commands that suggest suras as you type, `autocomplete`. To add a
//! command, add a file and list it in the functions below.

mod ayah;
mod quran;
mod quran_daily;
mod random;
mod recite;
mod recite_stop;
mod search;
mod surah;

use zaun_bot::prelude::*;
use zaun_bot::types::OptionValue;

use crate::QuranBot;
use crate::find;
use crate::suras::chapters;
use crate::text::Show;

/// Every command the bot offers; the host shows them in the command picker.
pub fn all() -> Vec<ApplicationCommand> {
    vec![
        ayah::definition(),
        surah::definition(),
        search::definition(),
        random::definition(),
        recite::definition(),
        recite_stop::definition(),
        quran_daily::definition(),
        quran::definition(),
    ]
}

/// Runs the command a member used.
pub fn run(bot: &mut QuranBot, ctx: &Context, command: &CommandData) {
    match command.name.as_str() {
        ayah::NAME => ayah::run(ctx, command),
        random::NAME => random::run(ctx, command),
        search::NAME => search::run(ctx, command),
        surah::NAME => surah::run(ctx, command),
        recite::NAME => recite::run(bot, ctx, command),
        recite_stop::NAME => recite_stop::run(bot, ctx),
        quran_daily::NAME => quran_daily::run(bot, ctx, command),
        quran::NAME => quran::run(ctx),
        _ => {}
    }
}

/// The suggestions for what a member is typing in a command's option.
pub fn autocomplete(command: &CommandData) -> Vec<Choice> {
    let Some((option, OptionValue::Text(typed))) = command.focused() else {
        return Vec::new();
    };
    let typed = typed.trim();
    match command.name.as_str() {
        ayah::NAME => ayah::autocomplete(option, typed),
        surah::NAME => surah::autocomplete(option, typed),
        recite::NAME => recite::autocomplete(option, typed),
        _ => Vec::new(),
    }
}

/// The `show` option of `/ayah` and `/random`.
fn show_option() -> CommandOptionBuilder {
    CommandOptionBuilder::string("show", "Arabic and English (the default), or one")
        .choice("Arabic and English", "both")
        .choice("Arabic only", "arabic")
        .choice("English only", "english")
}

/// What the member picked in `show` (both languages when nothing).
fn show(command: &CommandData) -> Show {
    match command.str("show") {
        Some("arabic") => Show::Arabic,
        Some("english") => Show::English,
        _ => Show::Both,
    }
}

/// Suras whose name or number starts like `typed`, for `/ayah` and `/recite`. The value is
/// the sura's number (`whole`: the whole sura) or its first aya. With a `:` or a number at
/// the end there is nothing to suggest: the member is typing ayat.
fn sura_choices(typed: &str, whole: bool) -> Vec<Choice> {
    if typed.contains(':') || typed.ends_with(|c: char| c.is_ascii_digit()) {
        return Vec::new();
    }
    find::suras(chapters(), typed)
        .into_iter()
        .take(25)
        .map(|c| {
            let label = format!(
                "{}. {} ({}) · {} ayat",
                c.id, c.name_simple, c.translated_name.name, c.verses_count
            );
            let value = if whole {
                c.id.to_string()
            } else {
                format!("{}:1", c.id)
            };
            text_choice(label, value)
        })
        .collect()
}
