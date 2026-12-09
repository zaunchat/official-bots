//! What the bot shows: the embeds for ayat and for a sura, the search results and its longer
//! messages, kept apart from the commands so they read as a whole. No host calls here.

use zaun_bot::prelude::*;

use crate::api::{self, Chapter, Search, Verse};
use crate::suras::chapter;

/// The embed colour: Open Color teal 8.
const TEAL: u32 = 0x0009_9268;
/// How much text one answer carries (the host allows 4000 in a message, 6000 in embeds).
const TEXT_MAX: usize = 3900;
/// The basmala, as quran.com gives aya 1:1 (shown before the first aya of a sura that has it).
const BASMALA: &str = "بِسْمِ ٱللَّهِ ٱلرَّحْمَـٰنِ ٱلرَّحِيمِ";
const CREDIT: &str =
    "From quran.com · English: M. M. Pickthall, The Meaning of the Glorious Koran (1930)";

/// How to show the ayat: both languages, or one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    Both,
    Arabic,
    English,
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

/// The embed for `verses` (one sura's, in order): `/ayah`, `/random` and the daily aya.
pub fn ayat_embed(c: &Chapter, verses: &[Verse], show: Show) -> EmbedBuilder {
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

/// The facts about a sura: `/surah`.
pub fn sura_embed(c: &Chapter) -> EmbedBuilder {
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

/// `/search`'s answer: how many ayat matched `words`, and the first of them, each with the
/// start of its English.
pub fn search_results(words: &str, found: &Search) -> String {
    if found.results.is_empty() {
        return format!("Nothing found for \"{words}\".");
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
    text
}

/// `/quran`: where the text, the translation and the audio come from, and what quran.com learns.
pub const SOURCES: &str = "**Where this comes from**\n\
     - The Arabic text, search and recitations come from **quran.com** \
     (<https://quran.com>): its API at api.quran.com and its audio at \
     verses.quran.com and mirrors.quranicaudio.com. These requests leave from \
     the community's host, so quran.com learns the host's address and what is \
     looked up; nothing about members is sent.\n\
     - The English is **Marmaduke Pickthall**'s *The Meaning of the Glorious \
     Koran* (1930), which is in the public domain.\n\
     - Recitations are decoded and re-encoded by the bot (to Opus, which voice \
     channels play), as they are recited.";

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

    #[test]
    fn search_results_name_the_sura_and_cut_long_english() {
        let found: Search = serde_json::from_value(serde_json::json!({
            "total_results": 991,
            "results": [{"verse_key": "56:80", "translations": [{"text": "A <em>Lord</em>"}]},
                        {"verse_key": "2:255", "translations": [{"text": "y".repeat(150)}]}],
        }))
        .unwrap();
        let text = search_results("lord", &found);
        assert!(text.starts_with("**991** results for \"lord\" (the first 2):\n"));
        assert!(text.contains("**56:80** Al-Waqi'ah · A Lord\n"));
        assert!(text.contains(&format!("**2:255** Al-Baqarah · {}…\n", "y".repeat(140))));
        assert!(text.ends_with("Results from quran.com's search."));
        let none: Search =
            serde_json::from_value(serde_json::json!({"total_results": 0, "results": []})).unwrap();
        assert_eq!(search_results("x", &none), "Nothing found for \"x\".");
    }
}
