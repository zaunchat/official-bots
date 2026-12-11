//! Raid detection: the bot counts joins itself. When `joins` new members arrive within
//! `window`, the community is under a raid for `duration` (and longer while joins keep
//! coming), and new members get the stricter challenge. The host's own raid alert reaches
//! only members holding Manage Safety, which this bot does not ask for. No host calls; tested
//! natively.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// When a raid starts and how long it lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaidRule {
    /// Joins within the window that make a raid.
    pub joins: u32,
    /// The window, seconds.
    pub window_s: u32,
    /// How long the stricter challenge stays on after the last burst, seconds.
    pub duration_s: u32,
}

impl Default for RaidRule {
    fn default() -> Self {
        Self {
            joins: 10,
            window_s: 60,
            duration_s: 30 * 60,
        }
    }
}

/// The recent joins, in memory (a restart forgets them; the raid itself is kept in storage).
#[derive(Debug, Default)]
pub struct Joins(VecDeque<u64>);

/// What a join means for the raid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing changes.
    Calm,
    /// A raid begins, until this (Unix ms).
    Starts(u64),
    /// The raid goes on, now until this.
    Extends(u64),
}

impl Joins {
    /// How many joins are in the window ending `now`.
    #[must_use]
    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// Counts a join at `now` under `rule`, with the raid currently running until `until`
    /// (0 for none).
    pub fn join(&mut self, rule: &RaidRule, now: u64, until: u64) -> Verdict {
        let window = u64::from(rule.window_s) * 1000;
        while self.0.front().is_some_and(|t| *t + window < now) {
            self.0.pop_front();
        }
        self.0.push_back(now);
        // Keep no more than the rule needs.
        while self.0.len() > rule.joins.max(1) as usize {
            self.0.pop_front();
        }
        let end = now + u64::from(rule.duration_s) * 1000;
        if until > now {
            // Under a raid, each join of a burst keeps it going.
            return if self.0.len() >= rule.joins.max(1) as usize && end > until {
                Verdict::Extends(end)
            } else {
                Verdict::Calm
            };
        }
        if rule.joins > 0 && self.0.len() >= rule.joins as usize {
            Verdict::Starts(end)
        } else {
            Verdict::Calm
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULE: RaidRule = RaidRule {
        joins: 3,
        window_s: 60,
        duration_s: 600,
    };

    #[test]
    fn a_burst_starts_a_raid() {
        let mut j = Joins::default();
        assert_eq!(j.join(&RULE, 1_000, 0), Verdict::Calm);
        assert_eq!(j.join(&RULE, 2_000, 0), Verdict::Calm);
        assert_eq!(j.join(&RULE, 3_000, 0), Verdict::Starts(603_000));
    }

    #[test]
    fn spread_out_joins_do_not() {
        let mut j = Joins::default();
        for t in 0..10 {
            assert_eq!(j.join(&RULE, t * 40_000, 0), Verdict::Calm);
        }
        assert!(j.count() <= 2);
    }

    #[test]
    fn a_raid_goes_on_while_the_burst_does() {
        let mut j = Joins::default();
        for t in [1_000, 2_000, 3_000] {
            j.join(&RULE, t, 0);
        }
        assert_eq!(j.join(&RULE, 10_000, 603_000), Verdict::Extends(610_000));
        // A lone join later does not extend it.
        assert_eq!(j.join(&RULE, 200_000, 610_000), Verdict::Calm);
    }

    #[test]
    fn zero_joins_turns_it_off() {
        let off = RaidRule { joins: 0, ..RULE };
        let mut j = Joins::default();
        for t in 0..50 {
            assert_eq!(j.join(&off, t, 0), Verdict::Calm);
        }
    }
}
