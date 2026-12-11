//! The slash commands. Each file holds one command: its definition (`definition`), what it
//! does (`run`, or one handler per sub-command) and, for the commands that suggest suras as
//! you type, `autocomplete`. To add a command, add a file and route it in [`router`].

mod ayah;
mod quran;
mod quran_daily;
mod random;
mod recite;
mod recite_stop;
mod search;
mod surah;

use zaun_bot::framework::Router;
use zaun_bot::prelude::*;
use zaun_bot::types::OptionValue;

use crate::QuranBot;
use crate::find;
use crate::suras::chapters;
use crate::text::Show;

/// Every command the bot offers, in the order the host shows them in the command picker, each
/// sent to its handler (and its autocomplete, for those that suggest suras).
pub fn router() -> Router<QuranBot> {
    Router::new()
        .command(ayah::definition(), ayah::run)
        .autocomplete(ayah::NAME, ayah::autocomplete)
        .command(surah::definition(), surah::run)
        .autocomplete(surah::NAME, surah::autocomplete)
        .command(search::definition(), search::run)
        .command(random::definition(), random::run)
        .command(recite::definition(), recite::run)
        .autocomplete(recite::NAME, recite::autocomplete)
        .command(recite_stop::definition(), recite_stop::run)
        .define(quran_daily::definition())
        .on(quran_daily::CHANNEL, quran_daily::channel)
        .on(quran_daily::OFF, quran_daily::off)
        .on(quran_daily::SHOW, quran_daily::show)
        .command(quran::definition(), quran::run)
}

/// What a member is typing in `option`, trimmed; `None` while they type in another option.
fn typed<'c>(command: &'c AutocompleteInteraction, option: &str) -> Option<&'c str> {
    match command.focused() {
        Some((name, OptionValue::Text(typed))) if name == option => Some(typed.trim()),
        _ => None,
    }
}

/// The `show` option of `/ayah` and `/random`.
fn show_option() -> CreateCommandOption {
    CreateCommandOption::string("show", "Arabic and English (the default), or one")
        .choice("Arabic and English", "both")
        .choice("Arabic only", "arabic")
        .choice("English only", "english")
}

/// What the member picked in `show` (both languages when nothing).
fn show(command: &CommandInteraction) -> Show {
    match command.option("show").string().ok() {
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

#[cfg(test)]
mod tests {
    use zaun_bot::InteractionContext;
    use zaun_bot::prelude::*;
    use zaun_bot::types::{
        ChoiceValue, CommandData, CommandKind, OptionKind, OptionValue, ReceivedOption, Resolved,
    };

    use crate::QuranBot;

    fn ctx() -> InteractionContext {
        InteractionContext {
            id: "I1".to_owned(),
            bot_id: "BOT".to_owned(),
            channel_id: "C1".to_owned(),
            member: Member {
                member_id: "M1".to_owned(),
                display_name: "Sam".to_owned(),
                role_ids: vec![],
                joined_at: 0,
                bot_id: None,
                voice_channel: None,
                status_text: None,
                status_emoji: None,
            },
            app_permissions: 0,
            locale: None,
            message: None,
            created_at: 0,
        }
    }

    /// `/name` with `option` focused, holding `typed`.
    fn typing(name: &str, option: &str, typed: &str) -> CommandData {
        CommandData {
            command_id: "CMD".to_owned(),
            name: name.to_owned(),
            kind: CommandKind::ChatInput,
            group: None,
            sub_command: None,
            options: vec![ReceivedOption {
                name: option.to_owned(),
                kind: OptionKind::String,
                value: OptionValue::Text(typed.to_owned()),
                focused: true,
            }],
            resolved: Resolved {
                members: vec![],
                roles: vec![],
                channels: vec![],
                messages: vec![],
                attachments: vec![],
            },
            target_id: None,
        }
    }

    /// The first suggestion's value (`Some(None)`: no suggestion; `None`: no route answered).
    fn first(name: &str, option: &str, typed: &str) -> Option<Option<String>> {
        let interaction = AutocompleteInteraction::new(ctx(), typing(name, option, typed));
        let responses = interaction.responses();
        let unrouted = super::router().dispatch(
            &mut QuranBot::default(),
            &Context::default(),
            Interaction::Autocomplete(interaction),
        );
        if unrouted.is_some() {
            return None;
        }
        let choices = responses.take();
        Some(choices.first().map(|c| match &c.value {
            ChoiceValue::Text(v) => v.clone(),
            other => format!("{other:?}"),
        }))
    }

    #[test]
    fn autocomplete_suggests_suras_in_each_command() {
        let some = |v: &str| Some(Some(v.to_owned()));
        // `/ayah`: the first aya; `/recite`: the whole sura; `/surah`: the sura. Typed text is
        // trimmed.
        assert_eq!(first("ayah", "reference", " al-kahf "), some("18:1"));
        assert_eq!(first("recite", "what", "al-kahf"), some("18"));
        assert_eq!(first("surah", "surah", "18"), some("18"));
        // Typing ayat, or in another option: nothing.
        assert_eq!(first("ayah", "reference", "18:"), Some(None));
        assert_eq!(first("recite", "what", "al-kahf 1"), Some(None));
        assert_eq!(first("ayah", "show", "al-kahf"), Some(None));
        // Commands without autocomplete: no route.
        assert_eq!(first("search", "words", "lord"), None);
    }

    /// The command definitions members see, as they were before the framework
    /// (`commands.snap`): any change to a name, description, option, permission or the order
    /// shows here.
    /// Runs `/name sub` (no options) through the router; the host calls it made.
    fn run(name: &str, sub: Option<&str>) -> Vec<zaun_bot::testing::Call> {
        zaun_bot::testing::reset();
        let mut data = typing(name, "x", "");
        data.options.clear();
        data.sub_command = sub.map(str::to_owned);
        let interaction = Interaction::Command(CommandInteraction::new(ctx(), data));
        let unrouted =
            super::router().dispatch(&mut QuranBot::default(), &Context::default(), interaction);
        assert!(unrouted.is_none());
        zaun_bot::testing::calls()
    }

    /// Settings answers stay private to whoever asked (the ephemeral flag), and a refusal that comes
    /// before any work is answered the same way.
    #[test]
    fn private_answers_stay_private() {
        let calls = run("quran-daily", Some("show"));
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert_eq!(calls[0].name, "interactions.respond");
        assert!(calls[0].args[1].contains("The daily aya is off."));
        assert!(
            calls[0].args[1].contains("MessageFlags(EPHEMERAL)"),
            "{:?}",
            calls[0]
        );

        let calls = run("recite-stop", None);
        assert!(calls[0].args[1].contains("I'm not reciting."));
        assert!(calls[0].args[1].contains("MessageFlags(EPHEMERAL)"));

        // `/recite` with no reference: refused before joining voice or fetching anything.
        let calls = run("recite", None);
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert!(calls[0].args[1].contains("MessageFlags(EPHEMERAL)"));
    }

    #[test]
    fn definitions_are_unchanged() {
        let now = format!("{:#?}", super::router().commands());
        assert_eq!(now, include_str!("commands.snap"));
    }
}
