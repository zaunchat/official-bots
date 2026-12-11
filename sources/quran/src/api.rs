//! The quran.com API (`api.quran.com/api/v4`): the Arabic text, Pickthall's translation, the
//! suras, search and recitations, and the recitations' audio files, which quran.com serves
//! from `verses.quran.com` and `mirrors.quranicaudio.com`. Only this module reaches the
//! network; the bot's `network` grant names exactly these three hosts.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The API's base.
pub const BASE: &str = "https://api.quran.com/api/v4";
/// Pickthall's translation (1930, in the public domain) in the quran.com API.
pub const PICKTHALL: u32 = 19;
/// How long one request may take.
const TIMEOUT_MS: u32 = 8000;
/// Where quran.com's relative audio paths live.
const AUDIO_BASE: &str = "https://verses.quran.com/";
/// The hosts audio may come from (the bot's grant).
pub const AUDIO_HOSTS: [&str; 2] = ["verses.quran.com", "mirrors.quranicaudio.com"];
/// One ranged request for audio: under the host's 4 MiB answer limit.
const AUDIO_PART: u64 = 3 << 20;
/// The largest aya recording the bot downloads.
const AUDIO_MAX: u64 = 24 << 20;

/// The reciters offered: quran.com recitation ids and names.
pub const RECITERS: [(u32, &str); 12] = [
    (7, "Mishary Rashid Alafasy"),
    (2, "AbdulBaset AbdulSamad (Murattal)"),
    (1, "AbdulBaset AbdulSamad (Mujawwad)"),
    (6, "Mahmoud Khalil Al-Husary"),
    (12, "Mahmoud Khalil Al-Husary (Muallim)"),
    (9, "Mohamed Siddiq al-Minshawi (Murattal)"),
    (8, "Mohamed Siddiq al-Minshawi (Mujawwad)"),
    (3, "Abdur-Rahman as-Sudais"),
    (10, "Sa'ud ash-Shuraym"),
    (4, "Abu Bakr al-Shatri"),
    (5, "Hani ar-Rifai"),
    (11, "Mohamed al-Tablawi"),
];

/// A reciter's name.
#[must_use]
pub fn reciter_name(id: u32) -> &'static str {
    RECITERS
        .iter()
        .find(|(i, _)| *i == id)
        .map_or("a reciter", |(_, n)| n)
}
/// The largest page `verses/by_chapter` serves.
pub const PAGE_MAX: u16 = 50;

/// A sura, as `chapters` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chapter {
    /// 1-114.
    pub id: u16,
    /// `Al-Baqarah`.
    pub name_simple: String,
    /// `البقرة`.
    pub name_arabic: String,
    /// `makkah` or `madinah`.
    pub revelation_place: String,
    /// Its place in the order of revelation.
    pub revelation_order: u16,
    /// Whether the basmala comes before its first aya (all but 1 and 9).
    pub bismillah_pre: bool,
    /// How many ayat it has.
    pub verses_count: u16,
    /// Its English name.
    pub translated_name: TranslatedName,
}

/// A translated name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslatedName {
    /// `The Cow`.
    pub name: String,
}

/// A translation of an aya.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Translation {
    /// The text; may hold HTML tags (`<em>` in search results, footnote marks).
    pub text: String,
}

/// An aya.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Verse {
    /// `2:255`.
    pub verse_key: String,
    /// 255.
    pub verse_number: u16,
    /// The Uthmani text.
    #[serde(default)]
    pub text_uthmani: String,
    /// The translations asked for.
    #[serde(default)]
    pub translations: Vec<Translation>,
}

impl Verse {
    /// The sura number, from the key.
    #[must_use]
    pub fn sura(&self) -> u16 {
        self.verse_key
            .split(':')
            .next()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }

    /// Pickthall's English, without tags.
    #[must_use]
    pub fn english(&self) -> String {
        self.translations
            .first()
            .map(|t| strip_tags(&t.text))
            .unwrap_or_default()
    }
}

/// One search result.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Hit {
    /// `2:255`.
    pub verse_key: String,
    /// The Arabic text.
    #[serde(default)]
    pub text: String,
    /// Pickthall's English, with the matched words in `<em>`.
    #[serde(default)]
    pub translations: Vec<Translation>,
}

/// A page of search results.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Search {
    /// How many ayat matched.
    pub total_results: u64,
    /// The first ones.
    pub results: Vec<Hit>,
}

#[derive(Deserialize)]
struct Chapters {
    chapters: Vec<Chapter>,
}

#[derive(Deserialize)]
struct OneVerse {
    verse: Verse,
}

#[derive(Deserialize)]
struct Verses {
    verses: Vec<Verse>,
}

#[derive(Deserialize)]
struct SearchBody {
    search: Search,
}

#[derive(Deserialize)]
struct AudioFile {
    verse_key: String,
    url: String,
}

#[derive(Deserialize)]
struct AudioFiles {
    audio_files: Vec<AudioFile>,
}

/// Why the API could not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// The request did not get through (not granted, refused, timeout, network).
    Unreachable(String),
    /// An answer that is not a success (the HTTP status).
    Status(u16),
    /// An answer that is not what the API documents.
    Shape(String),
}

impl ApiError {
    /// A sentence for the member.
    #[must_use]
    pub fn say(&self) -> String {
        match self {
            Self::Unreachable(why) => format!("I couldn't reach quran.com ({why})"),
            Self::Status(429) => {
                "quran.com asked me to slow down; try again in a minute".to_owned()
            }
            Self::Status(s) => format!("quran.com answered with an error ({s})"),
            Self::Shape(_) => "quran.com answered with something I didn't understand".to_owned(),
        }
    }
}

/// Text without its HTML tags and with the few entities the API uses turned back into
/// characters.
#[must_use]
pub fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    let mut in_sup = false;
    let mut tag = String::new();
    for c in text.chars() {
        match (in_tag, c) {
            (false, '<') => {
                in_tag = true;
                tag.clear();
            }
            (true, '>') => {
                in_tag = false;
                let name = tag
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                // Footnote marks (`<sup foot_note=…>1</sup>`) go with their number.
                if name == "sup" {
                    in_sup = !tag.starts_with('/');
                }
            }
            (true, c) => tag.push(c),
            (false, c) if !in_sup => out.push(c),
            (false, _) => {}
        }
    }
    out.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Percent-encodes a query value.
#[must_use]
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// One GET of `url`, with these extra headers.
fn fetch(
    url: &str,
    headers: Vec<(String, String)>,
) -> Result<zaun_bot::raw::http::Response, ApiError> {
    use zaun_bot::raw::http::{HttpError, Request};
    let req = Request {
        method: "GET".to_owned(),
        url: url.to_owned(),
        headers,
        body: None,
        timeout_ms: Some(TIMEOUT_MS),
    };
    let res = zaun_bot::raw::http::fetch(&req).map_err(|e| {
        ApiError::Unreachable(match e {
            HttpError::NotGranted(_) => "the owner hasn't granted me access to it".to_owned(),
            HttpError::Timeout => "it took too long".to_owned(),
            HttpError::TooLarge => "the answer was too large".to_owned(),
            HttpError::RefusedAddress | HttpError::InvalidUrl => "refused".to_owned(),
            HttpError::Transport(t) => t,
        })
    })?;
    if (200..300).contains(&res.status) {
        Ok(res)
    } else {
        Err(ApiError::Status(res.status))
    }
}

/// GETs `path` (after [`BASE`]) and reads the JSON answer.
fn get<T: DeserializeOwned>(path: &str) -> Result<T, ApiError> {
    let accept = vec![("accept".to_owned(), "application/json".to_owned())];
    let res = fetch(&format!("{BASE}{path}"), accept)?;
    serde_json::from_slice(&res.body).map_err(|e| ApiError::Shape(e.to_string()))
}

/// The full address of an audio path the API gives (`Alafasy/mp3/002255.mp3`,
/// `//mirrors.quranicaudio.com/…`), when it is on one of [`AUDIO_HOSTS`].
#[must_use]
pub fn audio_url(path: &str) -> Option<String> {
    let url = if let Some(rest) = path.strip_prefix("//") {
        format!("https://{rest}")
    } else if path.starts_with("https://") {
        path.to_owned()
    } else if path.contains("://") {
        return None;
    } else {
        format!("{AUDIO_BASE}{}", path.trim_start_matches('/'))
    };
    let host = url.strip_prefix("https://")?.split('/').next()?;
    AUDIO_HOSTS.contains(&host).then_some(url)
}

/// The audio addresses of sura `sura`'s ayat by `reciter`, page `page` (of 50): (aya
/// number, address).
///
/// # Errors
/// See [`ApiError`]; `Shape` for an address on a host the bot may not reach.
pub fn audio_page(reciter: u32, sura: u16, page: u16) -> Result<Vec<(u16, String)>, ApiError> {
    let path = format!("/recitations/{reciter}/by_chapter/{sura}?per_page={PAGE_MAX}&page={page}");
    get::<AudioFiles>(&path)?
        .audio_files
        .into_iter()
        .map(|f| {
            let n = f
                .verse_key
                .split(':')
                .nth(1)
                .and_then(|n| n.parse().ok())
                .ok_or_else(|| ApiError::Shape(f.verse_key.clone()))?;
            let url = audio_url(&f.url).ok_or_else(|| ApiError::Shape(f.url.clone()))?;
            Ok((n, url))
        })
        .collect()
}

/// The total length in a `Content-Range` answer (`bytes 0-3145727/5273815`).
fn range_total(res: &zaun_bot::raw::http::Response) -> Option<u64> {
    res.headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-range"))
        .and_then(|(_, v)| v.rsplit('/').next())
        .and_then(|t| t.trim().parse().ok())
}

/// Downloads one recording, in ranged parts so that no answer passes the host's limit.
///
/// # Errors
/// See [`ApiError`].
pub fn audio(url: &str) -> Result<Vec<u8>, ApiError> {
    let mut bytes: Vec<u8> = Vec::new();
    loop {
        let from = bytes.len() as u64;
        let range = format!("bytes={from}-{}", from + AUDIO_PART - 1);
        let res = fetch(url, vec![("range".to_owned(), range)])?;
        if res.status == 200 {
            return Ok(res.body); // the whole file at once
        }
        let total = range_total(&res).unwrap_or(0);
        if total > AUDIO_MAX {
            return Err(ApiError::Shape("the recording is too long".to_owned()));
        }
        if res.body.is_empty() {
            return Ok(bytes);
        }
        bytes.extend(res.body);
        if bytes.len() as u64 >= total {
            return Ok(bytes);
        }
    }
}

/// The 114 suras.
///
/// # Errors
/// See [`ApiError`].
pub fn chapters() -> Result<Vec<Chapter>, ApiError> {
    let list = get::<Chapters>("/chapters?language=en")?.chapters;
    if list.len() == 114 && list.iter().zip(1..).all(|(c, n)| c.id == n) {
        Ok(list)
    } else {
        Err(ApiError::Shape("not the 114 suras in order".to_owned()))
    }
}

const FIELDS: &str = "fields=text_uthmani";

/// Ayat `from..=to` of sura `sura` (at most [`PAGE_MAX`]), in order.
///
/// # Errors
/// See [`ApiError`].
pub fn verses(sura: u16, from: u16, to: u16) -> Result<Vec<Verse>, ApiError> {
    let mut out = Vec::new();
    let first_page = (from - 1) / PAGE_MAX + 1;
    let last_page = (to - 1) / PAGE_MAX + 1;
    for page in first_page..=last_page {
        let path = format!(
            "/verses/by_chapter/{sura}?translations={PICKTHALL}&{FIELDS}&per_page={PAGE_MAX}&page={page}"
        );
        out.extend(
            get::<Verses>(&path)?
                .verses
                .into_iter()
                .filter(|v| (from..=to).contains(&v.verse_number)),
        );
    }
    if out.len() == usize::from(to - from + 1) {
        Ok(out)
    } else {
        Err(ApiError::Shape(format!(
            "{} ayat for {sura}:{from}-{to}",
            out.len()
        )))
    }
}

/// A random aya.
///
/// # Errors
/// See [`ApiError`].
pub fn random() -> Result<Verse, ApiError> {
    Ok(get::<OneVerse>(&format!("/verses/random?translations={PICKTHALL}&{FIELDS}"))?.verse)
}

/// Ayat matching `words`, the first `size`.
///
/// # Errors
/// See [`ApiError`].
pub fn search(words: &str, size: u8) -> Result<Search, ApiError> {
    let path = format!(
        "/search?q={}&size={size}&page=1&translations={PICKTHALL}",
        encode(words)
    );
    Ok(get::<SearchBody>(&path)?.search)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn tags_and_entities_go() {
        assert_eq!(
            strip_tags("A revelation from the <em>Lord</em> of the <em>Worlds</em>."),
            "A revelation from the Lord of the Worlds."
        );
        assert_eq!(
            strip_tags("Guidance<sup foot_note=\"75\">1</sup> for those &amp; them"),
            "Guidance for those & them"
        );
        assert_eq!(strip_tags("&quot;Be!&quot;"), "\"Be!\"");
    }

    #[test]
    fn audio_addresses_stay_on_the_granted_hosts() {
        assert_eq!(
            audio_url("Alafasy/mp3/002255.mp3").as_deref(),
            Some("https://verses.quran.com/Alafasy/mp3/002255.mp3")
        );
        assert_eq!(
            audio_url("//mirrors.quranicaudio.com/everyayah/Husary_64kbps/002255.mp3").as_deref(),
            Some("https://mirrors.quranicaudio.com/everyayah/Husary_64kbps/002255.mp3")
        );
        assert_eq!(audio_url("//evil.example/x.mp3"), None);
        assert_eq!(audio_url("http://verses.quran.com/x.mp3"), None);
        assert_eq!(
            audio_url("https://verses.quran.com.evil.example/x.mp3"),
            None
        );
        assert_eq!(reciter_name(7), "Mishary Rashid Alafasy");
    }

    #[test]
    fn encodes_queries() {
        assert_eq!(encode("lord of the worlds"), "lord%20of%20the%20worlds");
        assert_eq!(encode("رب"), "%D8%B1%D8%A8");
        assert_eq!(encode("a&b=c"), "a%26b%3Dc");
    }

    #[test]
    fn reads_the_api_shapes() {
        let v: OneVerse = serde_json::from_str(
            r#"{"verse":{"id":262,"verse_number":255,"verse_key":"2:255","text_uthmani":"ٱللَّهُ","translations":[{"id":1,"resource_id":19,"text":"Allah! <em>x</em>"}]}}"#,
        )
        .unwrap();
        assert_eq!(v.verse.sura(), 2);
        assert_eq!(v.verse.english(), "Allah! x");
        let c: Chapters = serde_json::from_str(
            r#"{"chapters":[{"id":2,"revelation_place":"madinah","revelation_order":87,"bismillah_pre":true,"name_simple":"Al-Baqarah","name_complex":"Al-Baqarah","name_arabic":"البقرة","verses_count":286,"pages":[2,49],"translated_name":{"language_name":"english","name":"The Cow"}}]}"#,
        )
        .unwrap();
        assert_eq!(c.chapters[0].translated_name.name, "The Cow");
        let s: SearchBody = serde_json::from_str(
            r#"{"search":{"query":"q","total_results":991,"current_page":1,"total_pages":331,"results":[{"verse_key":"56:80","verse_id":1,"text":"t","highlighted":null,"words":[],"translations":[{"text":"A <em>Lord</em>"}]}]}}"#,
        )
        .unwrap();
        assert_eq!(s.search.total_results, 991);
        assert_eq!(s.search.results[0].verse_key, "56:80");
    }
}
