//! The 114 suras (names, meanings, lengths), built in from quran.com's `chapters`, so `/surah`,
//! the autocomplete and reading a reference need no request.

use std::sync::OnceLock;

use crate::api::Chapter;

/// The 114 suras, in order.
pub fn chapters() -> &'static [Chapter] {
    static C: OnceLock<Vec<Chapter>> = OnceLock::new();
    C.get_or_init(|| serde_json::from_str(include_str!("chapters.json")).unwrap_or_default())
}

/// Sura `n` (1 to 114).
pub fn chapter(n: u16) -> Option<&'static Chapter> {
    chapters().get(usize::from(n).checked_sub(1)?)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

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
}
