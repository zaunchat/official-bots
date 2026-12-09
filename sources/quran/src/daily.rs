//! The daily aya: what `/quran-daily` set up, and which aya each day gets. No host calls here;
//! posting it and its timer are in `events/timer.rs`.

use serde::{Deserialize, Serialize};

use crate::suras::chapters;

/// What `/quran-daily` set up, stored under [`crate::store::DAILY`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Daily {
    pub channel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_name: Option<String>,
    /// The hour (UTC) it is posted at.
    pub hour: u8,
    /// The last day (days since the epoch) an aya was posted.
    #[serde(default)]
    pub last_day: Option<u64>,
}

impl Daily {
    /// The channel, as the bot names it in its answers (`off` when there is none).
    pub fn label(&self) -> String {
        match (&self.channel, &self.channel_name) {
            (None, _) => "off".to_owned(),
            (Some(_), Some(n)) => format!("#{n}"),
            (Some(id), None) => format!("<#{id}>"),
        }
    }
}

/// The aya of day `day` (days since the epoch): every aya once in 6236 days, in a fixed,
/// scattered order (997 is prime and does not divide 6236).
pub fn aya_of_day(day: u64) -> (u16, u16) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_has_an_aya_and_the_cycle_visits_them_all() {
        let mut seen = std::collections::HashSet::new();
        for day in 0..6236 {
            seen.insert(aya_of_day(day));
        }
        assert_eq!(seen.len(), 6236);
    }
}
