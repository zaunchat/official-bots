//! Quran: `/ayah 2:255` shows an aya in Arabic with Pickthall's English, `/surah` a sura's
//! names and facts, `/search` finds ayat by words, `/random` picks one, `/quran-daily` posts
//! one a day in a channel, and `/recite` recites in the voice channel you are in.
//!
//! The text, the translation, search and the recitations come from quran.com
//! (`api.quran.com`, and its audio hosts `verses.quran.com` and `mirrors.quranicaudio.com`):
//! the bot's `network` grant names those three hosts and nothing else. The list of the 114
//! suras (names and lengths) is built in, so `/surah` and reading a reference need no request.

pub mod api;
pub mod find;
pub mod recite;

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use opus_pure::OpusEncoder;
use serde::{Deserialize, Serialize};
use zaun_bot::audio::{AudioFormat, StreamOptions};
use zaun_bot::prelude::*;
use zaun_bot::types::{OptionKind, OptionValue};
use zaun_bot::voice::VoiceEvent;
use zaun_bot::{storage, timers};

use api::{Chapter, Verse};
use find::Ref;
use recite::Transcoder;

/// `MANAGE_COMMUNITY`: who sets up the daily aya.
const MANAGE_COMMUNITY: u64 = 1 << 3;
const DAILY_KEY: &str = "daily";
const DAILY_TAG: &str = "daily";
const DAY_MS: u64 = 86_400_000;
const HOUR_MS: u64 = 3_600_000;
/// The embed colour: Open Color teal 8.
const TEAL: u32 = 0x0009_9268;
/// How much text one answer carries (the host allows 4000 in a message, 6000 in embeds).
const TEXT_MAX: usize = 3900;
/// Search results shown.
const RESULTS: u8 = 10;
/// The basmala, as quran.com gives aya 1:1 (shown before the first aya of a sura that has it).
const BASMALA: &str = "بِسْمِ ٱللَّهِ ٱلرَّحْمَـٰنِ ٱلرَّحِيمِ";
const CREDIT: &str =
    "From quran.com · English: M. M. Pickthall, The Meaning of the Glorious Koran (1930)";
/// The reciter when none is picked: Mishary Rashid Alafasy.
const DEFAULT_RECITER: u32 = 7;
/// Ask for more audio when less than this is buffered.
const LOW_WATER_MS: u32 = 1500;
/// Fill the buffer up to about this much (the host takes at most 3 s).
const FILL_MS: u32 = 2400;
/// Packets written at a time: 200 ms.
const BATCH: usize = 10;

/// The 114 suras, built in (from quran.com's `chapters`).
fn chapters() -> &'static [Chapter] {
    static C: OnceLock<Vec<Chapter>> = OnceLock::new();
    C.get_or_init(|| serde_json::from_str(include_str!("chapters.json")).unwrap_or_default())
}

fn chapter(n: u16) -> Option<&'static Chapter> {
    chapters().get(usize::from(n).checked_sub(1)?)
}

/// What `/quran-daily` set up, stored under `daily`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Daily {
    channel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    channel_name: Option<String>,
    /// The hour (UTC) it is posted at.
    hour: u8,
    /// The last day (days since the epoch) an aya was posted.
    #[serde(default)]
    last_day: Option<u64>,
}

impl Daily {
    fn label(&self) -> String {
        match (&self.channel, &self.channel_name) {
            (None, _) => "off".to_owned(),
            (Some(_), Some(n)) => format!("#{n}"),
            (Some(id), None) => format!("<#{id}>"),
        }
    }
}

/// A recitation in progress.
struct Recital {
    reciter: u32,
    sura: u16,
    /// The next aya to load, and the last one to recite.
    next: u16,
    last: u16,
    current: Option<Transcoder>,
    encoder: OpusEncoder,
    /// Audio addresses by page of 50 ayat.
    pages: HashMap<u16, Vec<(u16, String)>>,
    /// The audio stream is closing once what is buffered has played.
    closing: bool,
}

impl Recital {
    /// The address of aya `n`'s recording.
    fn url(&mut self, n: u16) -> Result<String, String> {
        let page = (n - 1) / api::PAGE_MAX + 1;
        if !self.pages.contains_key(&page) {
            let list = api::audio_page(self.reciter, self.sura, page).map_err(|e| e.say())?;
            self.pages.insert(page, list);
        }
        self.pages
            .get(&page)
            .and_then(|list| list.iter().find(|(a, _)| *a == n))
            .map(|(_, u)| u.clone())
            .ok_or_else(|| {
                format!(
                    "quran.com has no recording of {}:{n} by this reciter",
                    self.sura
                )
            })
    }

    /// Writes audio until about [`FILL_MS`] is buffered, loading the next ayat as each one
    /// ends; closes the stream after the last one.
    fn fill(&mut self) -> Result<(), String> {
        if self.closing {
            return Ok(());
        }
        loop {
            if self.current.as_ref().is_none_or(Transcoder::finished) {
                if self.next > self.last {
                    self.closing = true;
                    zaun_bot::Audio::close(true);
                    return Ok(());
                }
                let n = self.next;
                let url = self.url(n)?;
                let bytes = api::audio(&url).map_err(|e| e.say())?;
                self.current =
                    Some(Transcoder::new(bytes).map_err(|e| format!("{}:{n}: {e}", self.sura))?);
                self.next += 1;
            }
            let Some(t) = self.current.as_mut() else {
                continue;
            };
            let packets = t.packets(&mut self.encoder, BATCH)?;
            if packets.is_empty() {
                continue;
            }
            let buffered = zaun_bot::Audio::write_opus(&packets).map_err(|e| e.code)?;
            if buffered >= FILL_MS {
                return Ok(());
            }
        }
    }
}

#[derive(Default)]
struct QuranBot {
    daily: Daily,
    timer: Option<u64>,
    recital: Option<Recital>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// A number in Arabic-Indic digits, for the end-of-aya mark.
fn arabic_digits(n: u16) -> String {
    n.to_string()
        .chars()
        .map(|c| {
            c.to_digit(10)
                .and_then(|d| char::from_u32(0x0660 + d))
                .unwrap_or(c)
        })
        .collect()
}

/// The aya's text with its end mark: `… ﴿٢٥٥﴾`. The text itself is quran.com's, untouched.
fn arabic_line(text: &str, n: u16) -> String {
    format!("{text} \u{FD3F}{}\u{FD3E}", arabic_digits(n))
}

/// How to show the ayat: both languages, or one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Show {
    Both,
    Arabic,
    English,
}

fn show_option(command: &CommandData) -> Show {
    match command.str("show") {
        Some("arabic") => Show::Arabic,
        Some("english") => Show::English,
        _ => Show::Both,
    }
}

/// The embed for `verses` (one sura's, in order).
fn ayat_embed(c: &Chapter, verses: &[Verse], show: Show) -> EmbedBuilder {
    let (Some(first), Some(last)) = (verses.first(), verses.last()) else {
        return EmbedBuilder::new().description("Nothing to show.");
    };
    let mut text = String::new();
    // The basmala before a sura's first aya (it is aya 1 of sura 1 itself; sura 9 has none).
    if first.verse_number == 1 && c.bismillah_pre && show != Show::English {
        text.push_str(BASMALA);
        text.push_str("\n\n");
    }
    let mut shown = first.verse_number;
    for v in verses {
        let mut part = String::new();
        if show != Show::English {
            part.push_str(&arabic_line(&v.text_uthmani, v.verse_number));
            part.push('\n');
        }
        if show != Show::Arabic {
            if show == Show::English && verses.len() > 1 {
                part.push_str(&format!("**{}.** ", v.verse_number));
            }
            part.push_str(&v.english());
            part.push('\n');
        }
        part.push('\n');
        if text.chars().count() + part.chars().count() > TEXT_MAX {
            text.push_str(&format!(
                "*(The rest didn't fit: ask for {}:{}-{} next.)*",
                c.id, v.verse_number, last.verse_number
            ));
            break;
        }
        text.push_str(&part);
        shown = v.verse_number;
    }
    let span = if shown == first.verse_number {
        format!("{}:{}", c.id, shown)
    } else {
        format!("{}:{}-{}", c.id, first.verse_number, shown)
    };
    EmbedBuilder::new()
        .title(format!(
            "{} ({}) {span}",
            c.name_simple, c.translated_name.name
        ))
        .url(format!("https://quran.com/{}", span.replace(':', "/")))
        .color(TEAL)
        .description(text.trim_end().to_owned())
        .footer(CREDIT)
}

/// The facts about a sura.
fn sura_embed(c: &Chapter) -> EmbedBuilder {
    let place = match c.revelation_place.as_str() {
        "makkah" => "Mecca (Meccan)",
        "madinah" => "Medina (Medinan)",
        other => other,
    };
    EmbedBuilder::new()
        .title(format!("{}. {} · {}", c.id, c.name_simple, c.name_arabic))
        .url(format!("https://quran.com/{}", c.id))
        .color(TEAL)
        .field("Meaning", c.translated_name.name.clone(), true)
        .field("Ayat", c.verses_count.to_string(), true)
        .field("Revealed in", place, true)
        .field("Order of revelation", c.revelation_order.to_string(), true)
        .footer("From quran.com")
}

/// The aya of day `day` (days since the epoch): every aya once in 6236 days, in a fixed,
/// scattered order (997 is prime and does not divide 6236).
fn aya_of_day(day: u64) -> (u16, u16) {
    let total: u64 = chapters().iter().map(|c| u64::from(c.verses_count)).sum();
    let mut i = day.wrapping_mul(997).wrapping_add(254) % total.max(1);
    for c in chapters() {
        let n = u64::from(c.verses_count);
        if i < n {
            return (c.id, u16::try_from(i + 1).unwrap_or(1));
        }
        i -= n;
    }
    (1, 1)
}

/// What `/recite` recites: a reference, or a whole sura when only its name or number is
/// given.
fn recital_range(text: &str) -> Result<Ref, String> {
    let text = text.trim();
    let whole = !text.contains(':')
        && !text.rsplit(' ').next().is_some_and(|w| {
            w.chars().all(|c| c.is_ascii_digit() || c == '-') && text.contains(' ')
        });
    if whole {
        let found = find::suras(chapters(), text);
        let c = found
            .first()
            .ok_or_else(|| format!("I don't know the sura \"{text}\""))?;
        return Ok(Ref {
            sura: c.id,
            from: 1,
            to: c.verses_count,
        });
    }
    find::reference_up_to(chapters(), text, u16::MAX)
}

impl QuranBot {
    fn save(&self) -> Result<(), String> {
        let bytes = serde_json::to_vec(&self.daily).map_err(|e| e.to_string())?;
        storage::set(DAILY_KEY, &bytes).map_err(|e| e.code)
    }

    /// Posts today's aya if it is due and not posted yet, then sets the timer for the next.
    fn tick(&mut self) {
        if let Some(t) = self.timer.take() {
            timers::cancel(t);
        }
        let Some(channel) = self.daily.channel.clone() else {
            return;
        };
        let at = now();
        let today = at / DAY_MS;
        let due = today * DAY_MS + u64::from(self.daily.hour) * HOUR_MS;
        if at >= due && self.daily.last_day != Some(today) {
            let (s, n) = aya_of_day(today);
            match (chapter(s), api::verses(s, n, n)) {
                (Some(c), Ok(v)) => {
                    let body = Reply::new()
                        .content("**The aya of the day**")
                        .embed(ayat_embed(c, &v, Show::Both))
                        .silent()
                        .build();
                    match zaun_bot::messages::send(&channel, &body, None) {
                        Ok(_) => {
                            self.daily.last_day = Some(today);
                            if let Err(code) = self.save() {
                                log_info!("daily state not saved: {code}");
                            }
                        }
                        Err(e) => log_info!("daily aya not posted: {}", e.code),
                    }
                }
                (_, Err(e)) => log_info!("daily aya not fetched: {}", e.say()),
                (None, _) => {}
            }
        }
        // Tomorrow's, or a retry in an hour when today's could not be posted.
        let next = if at < due {
            due
        } else if self.daily.last_day == Some(today) {
            due + DAY_MS
        } else {
            at + HOUR_MS
        };
        match timers::after(next.saturating_sub(at).max(1000), DAILY_TAG) {
            Ok(id) => self.timer = Some(id),
            Err(e) => log_info!("no daily timer: {}", e.code),
        }
    }

    fn daily_command(&mut self, ctx: &Context, command: &CommandData) {
        let sub = command.sub_command.as_deref().unwrap_or_default();
        let answer = match sub {
            "channel" => {
                let Some(OptionValue::Id(id)) = command.value("channel") else {
                    let _ = ctx.reply_ephemeral("Pick a channel.");
                    return;
                };
                let hour = command.int("hour").unwrap_or(6);
                let hour = match u8::try_from(hour) {
                    Ok(h) if h <= 23 => h,
                    _ => {
                        let _ = ctx.reply_ephemeral("Pick an hour from 0 to 23 (UTC).");
                        return;
                    }
                };
                self.daily.channel_name = command
                    .resolved
                    .channels
                    .iter()
                    .find(|c| &c.channel_id == id)
                    .map(|c| c.name.clone());
                self.daily.channel = Some(id.clone());
                self.daily.hour = hour;
                format!(
                    "An aya will be posted in {} every day at {hour:02}:00 UTC.",
                    self.daily.label()
                )
            }
            "off" => {
                self.daily.channel = None;
                self.daily.channel_name = None;
                "The daily aya is off.".to_owned()
            }
            "show" => {
                let text = match self.daily.channel {
                    Some(_) => format!(
                        "The daily aya goes to {} at {:02}:00 UTC.",
                        self.daily.label(),
                        self.daily.hour
                    ),
                    None => "The daily aya is off.".to_owned(),
                };
                let _ = ctx.reply_ephemeral(text);
                return;
            }
            _ => return,
        };
        if let Err(code) = self.save() {
            log_info!("daily settings not saved: {code}");
            let _ =
                ctx.reply_ephemeral("I couldn't save that (my storage is not granted or full).");
            return;
        }
        let _ = ctx.reply_ephemeral(answer);
        self.tick();
    }

    fn stop_reciting(&mut self) -> bool {
        if self.recital.take().is_some() {
            zaun_bot::Audio::close(false);
            Voice::leave();
            true
        } else {
            false
        }
    }

    fn recite(&mut self, ctx: &Context, command: &CommandData) {
        let range = match recital_range(command.str("what").unwrap_or_default()) {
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
        self.stop_reciting();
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
        let mut recital = Recital {
            reciter,
            sura: range.sura,
            next: range.from,
            last: range.to,
            current: None,
            encoder,
            pages: HashMap::new(),
            closing: false,
        };
        if let Err(why) = recital.fill() {
            zaun_bot::Audio::close(false);
            Voice::leave();
            let _ = ctx.edit_original(format!("I couldn't recite: {why}."));
            return;
        }
        self.recital = Some(recital);
        let _ = ctx.edit_original(format!(
            "Reciting **{title}** in <#{voice_channel}>. `/recite-stop` stops it."
        ));
    }

    fn ayah(ctx: &Context, command: &CommandData) {
        let r = match find::reference(chapters(), command.str("reference").unwrap_or_default()) {
            Ok(r) => r,
            Err(why) => {
                let _ = ctx.reply_ephemeral(format!("I couldn't find that: {why}."));
                return;
            }
        };
        let Some(c) = chapter(r.sura) else { return };
        let _ = ctx.defer(false);
        let answer = match api::verses(r.sura, r.from, r.to) {
            Ok(v) => Reply::new().embed(ayat_embed(c, &v, show_option(command))),
            Err(e) => Reply::new().content(format!("{}.", e.say())),
        };
        let _ = ctx.edit_original(answer);
    }

    fn random(ctx: &Context, command: &CommandData) {
        let _ = ctx.defer(false);
        let answer = match api::random() {
            Ok(v) => match chapter(v.sura()) {
                Some(c) => Reply::new().embed(ayat_embed(c, &[v], show_option(command))),
                None => Reply::new().content("quran.com sent an aya I couldn't place."),
            },
            Err(e) => Reply::new().content(format!("{}.", e.say())),
        };
        let _ = ctx.edit_original(answer);
    }

    fn search(ctx: &Context, command: &CommandData) {
        let words = command.str("words").unwrap_or_default().trim().to_owned();
        let _ = ctx.defer(true);
        let found = match api::search(&words, RESULTS) {
            Ok(f) => f,
            Err(e) => {
                let _ = ctx.edit_original(format!("{}.", e.say()));
                return;
            }
        };
        if found.results.is_empty() {
            let _ = ctx.edit_original(format!("Nothing found for \"{words}\"."));
            return;
        }
        let mut text = format!(
            "**{}** result{} for \"{words}\"",
            found.total_results,
            if found.total_results == 1 { "" } else { "s" }
        );
        if found.total_results > found.results.len() as u64 {
            text.push_str(&format!(" (the first {}):", found.results.len()));
        } else {
            text.push(':');
        }
        text.push('\n');
        for hit in &found.results {
            let sura = hit
                .verse_key
                .split(':')
                .next()
                .and_then(|s| s.parse().ok())
                .and_then(chapter)
                .map_or("", |c| c.name_simple.as_str());
            let english = hit
                .translations
                .first()
                .map(|t| api::strip_tags(&t.text))
                .unwrap_or_default();
            let short: String = english.chars().take(140).collect();
            let more = if english.chars().count() > 140 {
                "…"
            } else {
                ""
            };
            text.push_str(&format!("**{}** {sura} · {short}{more}\n", hit.verse_key));
        }
        text.push_str("\nRead one with `/ayah`. Results from quran.com's search.");
        let _ = ctx.edit_original(text);
    }
}

impl Bot for QuranBot {
    fn on_start(&mut self, _: &Config) {
        self.daily = storage::get(DAILY_KEY)
            .ok()
            .flatten()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
    }

    fn commands(&mut self, _: &Config) -> Vec<ApplicationCommand> {
        // Timers do not survive a restart: set the next daily one again.
        self.tick();
        let show = || {
            CommandOptionBuilder::string("show", "Arabic and English (the default), or one")
                .choice("Arabic and English", "both")
                .choice("Arabic only", "arabic")
                .choice("English only", "english")
        };
        let mut reciter =
            CommandOptionBuilder::string("reciter", "Who recites (Mishary Alafasy if empty)");
        for (id, name) in api::RECITERS {
            reciter = reciter.choice(name, id.to_string());
        }
        vec![
            SlashCommand::new("ayah", "An aya in Arabic, with an English translation")
                .option(
                    CommandOptionBuilder::string(
                        "reference",
                        "Like 2:255, 1:1-7 or al-baqara 255 (up to 10 ayat)",
                    )
                    .required()
                    .length(1, 60)
                    .autocomplete(),
                )
                .option(show())
                .build(),
            SlashCommand::new(
                "surah",
                "A sura's names, meaning, place of revelation and length",
            )
            .option(
                CommandOptionBuilder::string("surah", "Its number or name, like 18 or al-kahf")
                    .required()
                    .length(1, 40)
                    .autocomplete(),
            )
            .build(),
            SlashCommand::new("search", "Find ayat by words, in English or Arabic")
                .option(
                    CommandOptionBuilder::string("words", "What to look for")
                        .required()
                        .length(2, 100),
                )
                .build(),
            SlashCommand::new("random", "A random aya")
                .option(show())
                .build(),
            SlashCommand::new("recite", "Recite a sura or ayat in your voice channel")
                .option(
                    CommandOptionBuilder::string(
                        "what",
                        "A sura (al-kahf, 18) or ayat (2:255, 67:1-30)",
                    )
                    .required()
                    .length(1, 60)
                    .autocomplete(),
                )
                .option(reciter)
                .build(),
            SlashCommand::new("recite-stop", "Stop reciting and leave the voice channel").build(),
            SlashCommand::new("quran-daily", "Post an aya every day in a channel")
                .default_member_permissions(MANAGE_COMMUNITY)
                .sub_command(
                    SubCommand::new("channel", "Post the daily aya in this channel")
                        .option(
                            CommandOptionBuilder::new(OptionKind::Channel, "channel", "Where")
                                .required(),
                        )
                        .option(
                            CommandOptionBuilder::integer("hour", "At this hour, UTC (6 if empty)")
                                .range(0.0, 23.0),
                        ),
                )
                .sub_command(SubCommand::new("off", "Stop the daily aya"))
                .sub_command(SubCommand::new("show", "Where and when it is posted"))
                .build(),
            SlashCommand::new(
                "quran",
                "Where this bot's text, translation and audio come from",
            )
            .build(),
        ]
    }

    fn on_command(&mut self, ctx: Context, command: CommandData) {
        match command.name.as_str() {
            "ayah" => Self::ayah(&ctx, &command),
            "random" => Self::random(&ctx, &command),
            "search" => Self::search(&ctx, &command),
            "surah" => {
                let query = command.str("surah").unwrap_or_default();
                match find::suras(chapters(), query).first() {
                    Some(c) => {
                        let _ = ctx.reply(Reply::new().embed(sura_embed(c)));
                    }
                    None => {
                        let _ = ctx.reply_ephemeral(format!(
                            "I don't know the sura \"{query}\". Try its number (1 to 114) or a \
                             name like al-kahf."
                        ));
                    }
                }
            }
            "recite" => self.recite(&ctx, &command),
            "recite-stop" => {
                let text = if self.stop_reciting() {
                    "Stopped."
                } else {
                    "I'm not reciting."
                };
                let _ = ctx.reply_ephemeral(text);
            }
            "quran-daily" => self.daily_command(&ctx, &command),
            "quran" => {
                let _ = ctx.reply_ephemeral(
                    "**Where this comes from**\n\
                     - The Arabic text, search and recitations come from **quran.com** \
                     (<https://quran.com>): its API at api.quran.com and its audio at \
                     verses.quran.com and mirrors.quranicaudio.com. These requests leave from \
                     the community's host, so quran.com learns the host's address and what is \
                     looked up; nothing about members is sent.\n\
                     - The English is **Marmaduke Pickthall**'s *The Meaning of the Glorious \
                     Koran* (1930), which is in the public domain.\n\
                     - Recitations are decoded and re-encoded by the bot (to Opus, which voice \
                     channels play), as they are recited.",
                );
            }
            _ => {}
        }
    }

    fn on_autocomplete(&mut self, _: Context, command: CommandData) -> Vec<Choice> {
        let Some((name, OptionValue::Text(typed))) = command.focused() else {
            return Vec::new();
        };
        let typed = typed.trim();
        match name {
            "surah" => find::suras(chapters(), typed)
                .into_iter()
                .take(25)
                .map(|c| {
                    text_choice(
                        format!(
                            "{}. {} · {} · {}",
                            c.id, c.name_simple, c.translated_name.name, c.name_arabic
                        ),
                        c.id.to_string(),
                    )
                })
                .collect(),
            "reference" | "what" => {
                // Typing a sura name suggests it; with numbers, there is nothing to suggest.
                if typed.contains(':') || typed.ends_with(|c: char| c.is_ascii_digit()) {
                    return Vec::new();
                }
                let whole = name == "what";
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
            _ => Vec::new(),
        }
    }

    fn on_timer(&mut self, _id: u64, tag: String) {
        if tag == DAILY_TAG {
            self.timer = None;
            self.tick();
        }
    }

    fn on_voice_event(&mut self, event: VoiceEvent) {
        match event {
            VoiceEvent::AudioLow(_) => {
                if let Some(r) = self.recital.as_mut()
                    && let Err(why) = r.fill()
                {
                    log_info!("recitation stopped: {why}");
                    self.stop_reciting();
                }
            }
            VoiceEvent::AudioClosed => {
                if self.recital.as_ref().is_some_and(|r| r.closing) {
                    self.recital = None;
                    Voice::leave();
                }
            }
            // Nobody is listening any more.
            VoiceEvent::MemberLeft(_) if Voice::state().participants.is_empty() => {
                self.stop_reciting();
            }
            VoiceEvent::Ended(_) => self.recital = None,
            _ => {}
        }
    }
}

export_bot!(QuranBot);

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn verse(sura: u16, n: u16, ar: &str, en: &str) -> Verse {
        serde_json::from_value(serde_json::json!({
            "verse_key": format!("{sura}:{n}"),
            "verse_number": n,
            "text_uthmani": ar,
            "translations": [{"text": en}],
        }))
        .unwrap()
    }

    fn desc(e: EmbedBuilder) -> (String, String, String) {
        let e = e.build();
        (
            e.title.unwrap_or_default(),
            e.description.unwrap_or_default(),
            e.url.unwrap_or_default(),
        )
    }

    #[test]
    fn the_built_in_suras_are_whole() {
        assert_eq!(chapters().len(), 114);
        let total: u32 = chapters().iter().map(|c| u32::from(c.verses_count)).sum();
        assert_eq!(total, 6236);
        assert_eq!(chapter(2).unwrap().name_simple, "Al-Baqarah");
        assert!(!chapter(1).unwrap().bismillah_pre);
        assert!(!chapter(9).unwrap().bismillah_pre);
        assert!(chapter(112).unwrap().bismillah_pre);
    }

    #[test]
    fn an_aya_with_its_basmala_mark_and_translation() {
        let c = chapter(112).unwrap();
        let v = [verse(
            112,
            1,
            "قُلْ هُوَ ٱللَّهُ أَحَدٌ",
            "Say: He is Allah, the One!",
        )];
        let (title, text, url) = desc(ayat_embed(c, &v, Show::Both));
        assert_eq!(title, "Al-Ikhlas (The Sincerity) 112:1");
        assert_eq!(url, "https://quran.com/112/1");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], BASMALA);
        assert_eq!(lines[2], "قُلْ هُوَ ٱللَّهُ أَحَدٌ \u{FD3F}١\u{FD3E}");
        assert_eq!(lines[3], "Say: He is Allah, the One!");
    }

    #[test]
    fn the_fatiha_has_no_extra_basmala_and_one_language_works() {
        let c = chapter(1).unwrap();
        let v = [
            verse(1, 1, "بِسْمِ", "In the name"),
            verse(1, 2, "ٱلْحَمْدُ", "Praise"),
        ];
        let (title, text, url) = desc(ayat_embed(c, &v, Show::Arabic));
        assert_eq!(title, "Al-Fatihah (The Opener) 1:1-2");
        assert_eq!(url, "https://quran.com/1/1-2");
        assert!(!text.contains(BASMALA));
        assert!(!text.contains("Praise"));
        let (_, en, _) = desc(ayat_embed(c, &v, Show::English));
        assert!(en.starts_with("**1.** In the name"));
    }

    #[test]
    fn long_text_is_cut_and_says_so() {
        let c = chapter(2).unwrap();
        let long = "x".repeat(2500);
        let v = [verse(2, 282, &long, &long), verse(2, 283, "y", "z")];
        let (title, text, _) = desc(ayat_embed(c, &v, Show::Both));
        assert!(text.contains("didn't fit"));
        assert!(title.ends_with("2:282"));
    }

    #[test]
    fn every_day_has_an_aya_and_the_cycle_visits_them_all() {
        let mut seen = std::collections::HashSet::new();
        for day in 0..6236 {
            seen.insert(aya_of_day(day));
        }
        assert_eq!(seen.len(), 6236);
    }

    #[test]
    fn what_to_recite() {
        let r = |s: &str| recital_range(s).unwrap();
        assert_eq!(
            r("al-kahf"),
            Ref {
                sura: 18,
                from: 1,
                to: 110
            }
        );
        assert_eq!(
            r("18"),
            Ref {
                sura: 18,
                from: 1,
                to: 110
            }
        );
        assert_eq!(
            r("2:255"),
            Ref {
                sura: 2,
                from: 255,
                to: 255
            }
        );
        assert_eq!(
            r("67:1-30"),
            Ref {
                sura: 67,
                from: 1,
                to: 30
            }
        );
        assert_eq!(
            r("al-baqarah 1-20"),
            Ref {
                sura: 2,
                from: 1,
                to: 20
            }
        );
        assert_eq!(
            r("The Cow"),
            Ref {
                sura: 2,
                from: 1,
                to: 286
            }
        );
        assert!(recital_range("nothing").is_err());
    }

    #[test]
    fn sura_facts_and_digits() {
        let e = sura_embed(chapter(18).unwrap()).build();
        assert_eq!(e.title.as_deref(), Some("18. Al-Kahf · الكهف"));
        assert!(
            e.fields
                .iter()
                .any(|f| f.name == "Ayat" && f.value == "110")
        );
        assert!(e.fields.iter().any(|f| f.value == "Mecca (Meccan)"));
        assert_eq!(arabic_digits(255), "٢٥٥");
    }
}
