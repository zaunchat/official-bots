//! `/recite al-kahf`: joins the voice channel the member is in and recites a sura or ayat
//! there, by the reciter they pick. One recitation at a time: a new one replaces the last.
//! The recitation itself (fetching, encoding, feeding the stream) is in `recital.rs`.

use zaun_bot::audio::{AudioFormat, StreamOptions};
use zaun_bot::prelude::*;

use crate::QuranBot;
use crate::recital::{LOW_WATER_MS, Recital};
use crate::suras::{chapter, chapters};
use crate::{api, find, recite};

pub const NAME: &str = "recite";
/// The reciter when none is picked: Mishary Rashid Alafasy.
const DEFAULT_RECITER: u32 = 7;

pub fn definition() -> ApplicationCommand {
    let mut reciter =
        CommandOptionBuilder::string("reciter", "Who recites (Mishary Alafasy if empty)");
    for (id, name) in api::RECITERS {
        reciter = reciter.choice(name, id.to_string());
    }
    SlashCommand::new(NAME, "Recite a sura or ayat in your voice channel")
        .option(
            CommandOptionBuilder::string("what", "A sura (al-kahf, 18) or ayat (2:255, 67:1-30)")
                .required()
                .length(1, 60)
                .autocomplete(),
        )
        .option(reciter)
        .build()
}

pub fn run(bot: &mut QuranBot, ctx: &Context, command: &CommandData) {
    let range = match find::recital_range(chapters(), command.str("what").unwrap_or_default()) {
        Ok(r) => r,
        Err(why) => {
            let _ = ctx.reply_ephemeral(format!("I couldn't find that: {why}."));
            return;
        }
    };
    let Some(voice_channel) = ctx.member.voice_channel.clone() else {
        let _ = ctx.reply_ephemeral("Join a voice channel first, then use /recite.");
        return;
    };
    let reciter = command
        .str("reciter")
        .and_then(|r| r.parse::<u32>().ok())
        .filter(|r| api::RECITERS.iter().any(|(id, _)| id == r))
        .unwrap_or(DEFAULT_RECITER);
    let Some(c) = chapter(range.sura) else { return };
    let encoder = match recite::encoder() {
        Ok(e) => e,
        Err(why) => {
            let _ = ctx.reply_ephemeral(format!("I can't recite now ({why})."));
            return;
        }
    };
    let _ = ctx.defer(false);
    bot.stop_reciting();
    if let Err(e) = Voice::join(&voice_channel) {
        let why = match (e.code.as_str(), e.detail.as_deref()) {
            ("FORBIDDEN" | "NOT_GRANTED", _) => "I may not join or speak there (the owner \
                 grants voice, and the channel must let me connect and speak)"
                .to_owned(),
            ("CONFLICT", Some("no_relay")) => {
                "this host has no voice relay set up for bots".to_owned()
            }
            (code, _) => code.to_owned(),
        };
        let _ = ctx.edit_original(format!("I couldn't join your voice channel: {why}."));
        return;
    }
    let span = if range.from == 1 && range.to == c.verses_count {
        format!("{} ({})", c.name_simple, c.translated_name.name)
    } else if range.from == range.to {
        format!("{} {}:{}", c.name_simple, c.id, range.from)
    } else {
        format!("{} {}:{}-{}", c.name_simple, c.id, range.from, range.to)
    };
    let title = format!("{span} · {}", api::reciter_name(reciter));
    let opened = zaun_bot::Audio::open(&StreamOptions {
        format: AudioFormat::Opus,
        low_water_ms: Some(LOW_WATER_MS),
        title: Some(title.clone()),
    });
    if let Err(e) = opened {
        Voice::leave();
        let _ = ctx.edit_original(format!("I couldn't start the audio ({}).", e.code));
        return;
    }
    let mut recital = Recital::new(reciter, range, encoder);
    if let Err(why) = recital.fill() {
        zaun_bot::Audio::close(false);
        Voice::leave();
        let _ = ctx.edit_original(format!("I couldn't recite: {why}."));
        return;
    }
    bot.recital = Some(recital);
    let _ = ctx.edit_original(format!(
        "Reciting **{title}** in <#{voice_channel}>. `/recite-stop` stops it."
    ));
}

/// Typing a sura's name in `what` suggests the whole sura.
pub fn autocomplete(option: &str, typed: &str) -> Vec<Choice> {
    if option != "what" {
        return Vec::new();
    }
    super::sura_choices(typed, true)
}
