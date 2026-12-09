//! Finding things: a sura by number or name, an aya reference (`2:255`, `al-baqara 255`,
//! `البقرة 255`, `1:1-7`), and what `/recite` recites (a whole sura, or ayat).

use crate::api::Chapter;

/// The most ayat one `/ayah` shows.
pub const RANGE_MAX: u16 = 10;

/// An aya, or a run of ayat of one sura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ref {
    /// The sura.
    pub sura: u16,
    /// The first aya.
    pub from: u16,
    /// The last aya (`from` for one).
    pub to: u16,
}

/// Arabic letters folded for search: no harakat or tatweel, one alif, one ya, one ha.
#[must_use]
pub fn fold_arabic(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c {
            // Harakat, Quranic marks, superscript alif, tatweel.
            '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{06D6}'..='\u{06ED}' | '\u{0640}' => None,
            'أ' | 'إ' | 'آ' | 'ٱ' => Some('ا'),
            'ى' | 'ئ' => Some('ي'),
            'ؤ' => Some('و'),
            'ة' => Some('ه'),
            c => Some(c),
        })
        .collect()
}

/// Latin text folded for matching: lowercase letters and digits only, long vowels made short
/// (Tanzil writes `Al-Faatiha` and `Yaseen`, people write `fatiha` and `yasin`).
#[must_use]
pub fn fold_latin(text: &str) -> String {
    let lower = text.to_lowercase().replace("ee", "i").replace("oo", "u");
    let mut out = String::new();
    for c in lower.chars().filter(char::is_ascii_alphanumeric) {
        if "aeiou".contains(c) && out.ends_with(c) {
            continue;
        }
        out.push(c);
    }
    out
}

/// A sura name folded for matching: Latin or Arabic, without the article (`al-`, `an-`,
/// `ال`), a trailing `h` (`baqarah`) or `the` (`The Cow`).
#[must_use]
pub fn fold_name(text: &str) -> String {
    let t = text.trim();
    if t.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) {
        let a = fold_arabic(t).replace(' ', "");
        return a.strip_prefix("ال").unwrap_or(&a).to_owned();
    }
    let lower = t.to_lowercase();
    let lower = lower.strip_prefix("the ").unwrap_or(&lower);
    let mut f = fold_latin(lower);
    for article in [
        "al", "an", "ar", "as", "ash", "at", "az", "ad", "adh", "aal", "ath", "az",
    ] {
        if let Some(rest) = f.strip_prefix(article)
            && lower.starts_with(article)
            && lower[article.len()..].starts_with(['-', ' ', '\''])
        {
            f = rest.to_owned();
            break;
        }
    }
    f.strip_suffix('h').map_or(f.clone(), str::to_owned)
}

/// The suras whose names match `query` (a number, or part of a name in Latin letters, English
/// or Arabic), best first: a number or an exact name, then names starting with it, then
/// names holding it.
#[must_use]
pub fn suras<'q>(q: &'q [Chapter], query: &str) -> Vec<&'q Chapter> {
    let query = query.trim();
    if query.is_empty() {
        return q.iter().collect();
    }
    if let Ok(n) = query.parse::<usize>() {
        return n
            .checked_sub(1)
            .and_then(|i| q.get(i))
            .into_iter()
            .collect();
    }
    let want = fold_name(query);
    if want.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<(u8, &Chapter)> = q
        .iter()
        .filter_map(|s| {
            let names = [
                fold_name(&s.name_simple),
                fold_name(&s.translated_name.name),
                fold_name(&s.name_arabic),
            ];
            let rank = if names.contains(&want) {
                0
            } else if names.iter().any(|n| n.starts_with(&want)) {
                1
            } else if names.iter().any(|n| n.contains(&want)) {
                2
            } else {
                return None;
            };
            Some((rank, s))
        })
        .collect();
    ranked.sort_by_key(|(rank, s)| (*rank, s.id));
    ranked.into_iter().map(|(_, s)| s).collect()
}

/// Reads a reference: `2:255`, `2 255`, `2:255-257`, `al-baqara 255`, `al-baqara:255`,
/// `البقرة 255`. A sura alone means its first aya.
///
/// # Errors
/// A sentence for the member.
pub fn reference(q: &[Chapter], text: &str) -> Result<Ref, String> {
    reference_up_to(q, text, RANGE_MAX)
}

/// [`reference`], with ranges of up to `max` ayat.
///
/// # Errors
/// A sentence for the member.
pub fn reference_up_to(q: &[Chapter], text: &str, max: u16) -> Result<Ref, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("say which aya, like 2:255 or al-baqara 255".to_owned());
    }
    // Split the sura (before the last `:` or space) from the aya part.
    let (sura_part, aya_part) = match text.rfind([':', ' ']) {
        Some(i)
            if text[i + 1..]
                .trim()
                .starts_with(|c: char| c.is_ascii_digit()) =>
        {
            (text[..i].trim(), Some(text[i + 1..].trim()))
        }
        _ => (text, None),
    };
    let found = suras(q, sura_part);
    let Some(sura) = found.first() else {
        return Err(format!("I don't know the sura \"{sura_part}\""));
    };
    let (from, to) = match aya_part {
        None => (1, 1),
        Some(a) => {
            let (x, y) = a
                .split_once('-')
                .map_or((a, a), |(x, y)| (x.trim(), y.trim()));
            let x: u16 = x
                .parse()
                .map_err(|_| format!("\"{a}\" is not an aya number"))?;
            let y: u16 = y
                .parse()
                .map_err(|_| format!("\"{a}\" is not an aya number"))?;
            (x, y)
        }
    };
    if from == 0 || to < from {
        return Err("aya numbers start at 1, and a range goes up, like 2:255-257".to_owned());
    }
    if to > sura.verses_count {
        return Err(format!(
            "{} ({}) has {} ayat",
            sura.name_simple, sura.id, sura.verses_count
        ));
    }
    if to - from >= max {
        return Err(format!("at most {max} ayat at a time"));
    }
    Ok(Ref {
        sura: sura.id,
        from,
        to,
    })
}

/// What `/recite` recites: a reference, or a whole sura when only its name or number is
/// given.
///
/// # Errors
/// A sentence for the member.
pub fn recital_range(q: &[Chapter], text: &str) -> Result<Ref, String> {
    let text = text.trim();
    let whole = !text.contains(':')
        && !text.rsplit(' ').next().is_some_and(|w| {
            w.chars().all(|c| c.is_ascii_digit() || c == '-') && text.contains(' ')
        });
    if whole {
        let found = suras(q, text);
        let c = found
            .first()
            .ok_or_else(|| format!("I don't know the sura \"{text}\""))?;
        return Ok(Ref {
            sura: c.id,
            from: 1,
            to: c.verses_count,
        });
    }
    reference_up_to(q, text, u16::MAX)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::suras::chapters;

    fn r(sura: u16, from: u16, to: u16) -> Ref {
        Ref { sura, from, to }
    }

    #[test]
    fn references() {
        let q = chapters();
        assert_eq!(reference(q, "2:255").unwrap(), r(2, 255, 255));
        assert_eq!(reference(q, " 2 255 ").unwrap(), r(2, 255, 255));
        assert_eq!(reference(q, "1:1-7").unwrap(), r(1, 1, 7));
        assert_eq!(reference(q, "al-baqara 255").unwrap(), r(2, 255, 255));
        assert_eq!(reference(q, "Al-Baqarah:255").unwrap(), r(2, 255, 255));
        assert_eq!(reference(q, "البقرة 255").unwrap(), r(2, 255, 255));
        assert_eq!(reference(q, "yasin 1").unwrap().sura, 36);
        assert_eq!(reference(q, "The Cow 2").unwrap(), r(2, 2, 2));
        assert_eq!(reference(q, "ikhlas").unwrap(), r(112, 1, 1));
        assert_eq!(reference(q, "112").unwrap(), r(112, 1, 1));
    }

    #[test]
    fn bad_references_say_why() {
        let q = chapters();
        assert!(reference(q, "").unwrap_err().contains("which aya"));
        assert!(reference(q, "1:8").unwrap_err().contains("has 7 ayat"));
        assert!(reference(q, "115:1").unwrap_err().contains("don't know"));
        assert!(reference(q, "2:0").is_err());
        assert!(reference(q, "2:5-3").is_err());
        assert!(reference(q, "2:1-11").unwrap_err().contains("at most 10"));
        assert!(
            reference(q, "nothing 3")
                .unwrap_err()
                .contains("don't know")
        );
    }

    #[test]
    fn sura_names() {
        let q = chapters();
        let first = |s: &str| suras(q, s).first().map(|s| s.id);
        assert_eq!(first("fatiha"), Some(1));
        assert_eq!(first("Al-Fatihah"), Some(1));
        assert_eq!(first("الفاتحة"), Some(1));
        assert_eq!(first("فاتحه"), Some(1));
        assert_eq!(first("baqarah"), Some(2));
        assert_eq!(first("baqara"), Some(2));
        assert_eq!(first("the cow"), Some(2));
        assert_eq!(first("kahf"), Some(18));
        assert_eq!(first("Maryam"), Some(19));
        assert_eq!(first("rahman"), Some(55));
        assert_eq!(first("nas"), Some(114));
        assert_eq!(first("114"), Some(114));
        assert_eq!(first("0"), None);
        assert_eq!(first("115"), None);
        assert_eq!(suras(q, "").len(), 114);
    }

    #[test]
    fn folding() {
        assert_eq!(fold_arabic("ٱلرَّحْمَـٰنِ"), "الرحمن");
        assert_eq!(fold_arabic("إِلَىٰ"), "الي");
        assert_eq!(fold_latin("Al-Faatiha"), "alfatiha");
        assert_eq!(fold_name("Al-Baqara"), "baqara");
        assert_eq!(fold_name("al baqarah"), "baqara");
        assert_eq!(fold_name("Ash-Shu'araa"), "shuara");
        assert_eq!(fold_name("Asr"), "asr");
    }

    #[test]
    fn what_to_recite() {
        let q = chapters();
        let range = |s: &str| recital_range(q, s).unwrap();
        assert_eq!(range("al-kahf"), r(18, 1, 110));
        assert_eq!(range("18"), r(18, 1, 110));
        assert_eq!(range("2:255"), r(2, 255, 255));
        assert_eq!(range("67:1-30"), r(67, 1, 30));
        assert_eq!(range("al-baqarah 1-20"), r(2, 1, 20));
        assert_eq!(range("The Cow"), r(2, 1, 286));
        assert!(recital_range(q, "nothing").is_err());
    }
}
