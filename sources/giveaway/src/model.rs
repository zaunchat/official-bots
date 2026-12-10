//! A giveaway and what happens to it: entering and leaving, ending with a draw, rerolling, and
//! which ended ones to forget. No host calls here, so it is tested natively.
//!
//! A giveaway is kept in two parts: the [`Giveaway`] itself (small; the list, the card and the
//! timers need only it) and its [`Entrants`] (who entered, which can be thousands).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::draw::{self, Random};

/// The most winners a giveaway may have.
pub const MAX_WINNERS: u8 = 20;
/// The longest prize, in characters.
pub const MAX_PRIZE_CHARS: usize = 200;
/// The most entrants one giveaway takes.
pub const MAX_ENTRANTS: usize = 5000;
/// The most giveaways running at once in a community.
pub const MAX_RUNNING: usize = 20;
/// How long an ended giveaway is kept, so it can be rerolled: 7 days.
pub const KEEP_ENDED_SECS: u64 = 7 * 86_400;
/// The most ended giveaways kept at once (the newest).
pub const KEEP_ENDED: usize = 10;
/// The card's entry count is updated at most this often, in milliseconds.
pub const CARD_EVERY_MS: u64 = 5_000;

/// Whether a giveaway is still open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Taking entries until `ends_at`.
    Running,
    /// Drawn; kept for rerolls until it is forgotten.
    Ended,
}

/// A giveaway, as stored under `g:<number>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Giveaway {
    /// Its number in this community (`#7`), counted from 1 and never reused.
    pub number: u32,
    /// What is given away.
    pub prize: String,
    /// How many win.
    pub winners: u8,
    /// The channel of its card, and its name then (for the list).
    pub channel: String,
    pub channel_name: Option<String>,
    /// The card's message, once posted.
    pub message: Option<String>,
    /// Who started it (member id), and their name then.
    pub host: String,
    pub host_name: String,
    /// Whether the host may enter and win.
    pub host_can_win: bool,
    /// Only members with this role may enter, and its name then.
    pub role: Option<String>,
    pub role_name: Option<String>,
    /// Unix seconds.
    pub started_at: u64,
    pub ends_at: u64,
    pub status: Status,
    /// When it ended (Unix seconds).
    pub ended_at: Option<u64>,
    /// How many entered (kept here so the card and the list need not read the entrants).
    pub entries: usize,
    /// The winners of the draw when it ended.
    pub drawn: Vec<String>,
    /// Winners drawn later by `/giveaway reroll`, in order.
    pub rerolled: Vec<String>,
}

/// Who entered a giveaway, as stored under `e:<number>`: member id → their name when they
/// entered (for the card and the list of winners).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entrants(pub BTreeMap<String, String>);

/// What pressing **Enter** did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entered {
    /// A new entry.
    New,
    /// They were in already.
    Already,
}

/// Why someone can't enter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The giveaway is over.
    Closed,
    /// The host chose not to take part.
    Host,
    /// Bots don't take part.
    Bot,
    /// The giveaway is for a role they don't have (its name, if known).
    MissingRole(Option<String>),
    /// [`MAX_ENTRANTS`] entered already.
    Full,
}

impl Refusal {
    /// The sentence the member reads.
    pub fn say(&self) -> String {
        match self {
            Refusal::Closed => "This giveaway has ended.".to_owned(),
            Refusal::Host => {
                "You're hosting this giveaway, and chose not to take part in it.".to_owned()
            }
            Refusal::Bot => "Bots can't enter giveaways.".to_owned(),
            Refusal::MissingRole(Some(name)) => {
                format!("This giveaway is only for members with the **{name}** role.")
            }
            Refusal::MissingRole(None) => {
                "This giveaway is only for members with a role you don't have.".to_owned()
            }
            Refusal::Full => {
                format!("This giveaway is full: {MAX_ENTRANTS} members entered already.")
            }
        }
    }
}

/// Who pressed a button: what entering needs to know about them.
pub struct Member<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub roles: &'a [String],
    pub is_bot: bool,
}

/// What a draw found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// These won.
    Won(Vec<String>),
    /// Nobody entered.
    NoEntries,
    /// People entered, but none of them can win (any more).
    NoneEligible,
}

impl Giveaway {
    /// Whether it is still taking entries.
    pub fn is_running(&self) -> bool {
        self.status == Status::Running
    }

    /// Everyone who has won it so far: the draw, then the rerolls.
    pub fn won(&self) -> impl Iterator<Item = &String> {
        self.drawn.iter().chain(&self.rerolled)
    }

    /// Whether `member` may win (the draw also asks the host whether they are still here).
    pub fn can_win(&self, member: &str) -> bool {
        self.host_can_win || member != self.host
    }

    /// `member` presses **Enter**.
    ///
    /// # Errors
    /// Why they can't enter.
    pub fn enter(&mut self, entrants: &mut Entrants, member: &Member) -> Result<Entered, Refusal> {
        if !self.is_running() {
            return Err(Refusal::Closed);
        }
        if entrants.0.contains_key(member.id) {
            return Ok(Entered::Already);
        }
        if member.is_bot {
            return Err(Refusal::Bot);
        }
        if !self.can_win(member.id) {
            return Err(Refusal::Host);
        }
        if let Some(role) = &self.role
            && !member.roles.iter().any(|r| r == role)
        {
            return Err(Refusal::MissingRole(self.role_name.clone()));
        }
        if entrants.0.len() >= MAX_ENTRANTS {
            return Err(Refusal::Full);
        }
        let name: String = member.name.chars().take(64).collect();
        entrants.0.insert(member.id.to_owned(), name);
        self.entries = entrants.0.len();
        Ok(Entered::New)
    }

    /// `member` leaves. Whether they were in.
    ///
    /// # Errors
    /// [`Refusal::Closed`] once it has ended.
    pub fn leave(&mut self, entrants: &mut Entrants, member: &str) -> Result<bool, Refusal> {
        if !self.is_running() {
            return Err(Refusal::Closed);
        }
        let was_in = entrants.0.remove(member).is_some();
        self.entries = entrants.0.len();
        Ok(was_in)
    }

    /// Ends it at `now`: draws [`Giveaway::winners`] among the entrants that `eligible` accepts.
    /// Does nothing (and draws nobody) when it has ended already.
    pub fn end<R: Random>(
        &mut self,
        entrants: &Entrants,
        now: u64,
        rng: &mut R,
        eligible: impl FnMut(&str) -> bool,
    ) -> Outcome {
        if !self.is_running() {
            return Outcome::Won(Vec::new());
        }
        self.status = Status::Ended;
        self.ended_at = Some(now);
        self.entries = entrants.0.len();
        let outcome = self.draw(entrants, usize::from(self.winners), rng, eligible);
        if let Outcome::Won(won) = &outcome {
            self.drawn.clone_from(won);
        }
        outcome
    }

    /// Draws `count` more winners among the entrants who haven't won yet.
    ///
    /// # Errors
    /// [`Refusal::Closed`] turned around: a running giveaway can't be rerolled.
    pub fn reroll<R: Random>(
        &mut self,
        entrants: &Entrants,
        count: usize,
        rng: &mut R,
        eligible: impl FnMut(&str) -> bool,
    ) -> Result<Outcome, Refusal> {
        if self.is_running() {
            return Err(Refusal::Closed);
        }
        let outcome = self.draw(entrants, count, rng, eligible);
        if let Outcome::Won(won) = &outcome {
            self.rerolled.extend(won.iter().cloned());
        }
        Ok(outcome)
    }

    fn draw<R: Random>(
        &self,
        entrants: &Entrants,
        count: usize,
        rng: &mut R,
        mut eligible: impl FnMut(&str) -> bool,
    ) -> Outcome {
        if entrants.0.is_empty() {
            return Outcome::NoEntries;
        }
        let pool: Vec<&str> = entrants
            .0
            .keys()
            .map(String::as_str)
            .filter(|m| self.can_win(m) && !self.won().any(|w| w == m))
            .collect();
        let won = draw::pick(&pool, count, rng, |m| eligible(m));
        if won.is_empty() {
            Outcome::NoneEligible
        } else {
            Outcome::Won(won)
        }
    }
}

/// What to do about the card after an entry changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refresh {
    /// Edit it now.
    Now,
    /// Edit it in this many milliseconds (arm a timer).
    After(u64),
    /// An edit is already on its way.
    Pending,
}

/// When to update the card's entry count: at most once per [`CARD_EVERY_MS`], so a rush of
/// entries makes one edit, not one each. `last_ms` is when it was last edited.
pub fn refresh(now_ms: u64, last_ms: Option<u64>, pending: bool) -> Refresh {
    if pending {
        return Refresh::Pending;
    }
    match last_ms {
        Some(last) if now_ms.saturating_sub(last) < CARD_EVERY_MS => {
            Refresh::After(CARD_EVERY_MS - now_ms.saturating_sub(last))
        }
        _ => Refresh::Now,
    }
}

/// The ended giveaways to forget at `now`: those ended more than [`KEEP_ENDED_SECS`] ago, and
/// all but the newest [`KEEP_ENDED`].
pub fn to_forget(all: &[Giveaway], now: u64) -> Vec<u32> {
    let mut ended: Vec<&Giveaway> = all.iter().filter(|g| !g.is_running()).collect();
    ended.sort_by_key(|g| std::cmp::Reverse((g.ended_at.unwrap_or(0), g.number)));
    ended
        .iter()
        .enumerate()
        .filter(|(i, g)| {
            *i >= KEEP_ENDED || now.saturating_sub(g.ended_at.unwrap_or(0)) > KEEP_ENDED_SECS
        })
        .map(|(_, g)| g.number)
        .collect()
}

/// Checks the prize as typed: trimmed, not empty, at most [`MAX_PRIZE_CHARS`], on one line.
///
/// # Errors
/// A sentence for whoever typed it.
pub fn prize(text: &str) -> Result<String, String> {
    let prize = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if prize.is_empty() {
        return Err("say what you're giving away".to_owned());
    }
    if prize.chars().count() > MAX_PRIZE_CHARS {
        return Err(format!(
            "the prize can be at most {MAX_PRIZE_CHARS} characters"
        ));
    }
    Ok(prize)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::draw::SplitMix64;

    fn giveaway() -> Giveaway {
        Giveaway {
            number: 7,
            prize: "A mug".to_owned(),
            winners: 2,
            channel: "c1".to_owned(),
            channel_name: Some("general".to_owned()),
            message: Some("msg".to_owned()),
            host: "host".to_owned(),
            host_name: "Hana".to_owned(),
            host_can_win: true,
            role: None,
            role_name: None,
            started_at: 1000,
            ends_at: 4600,
            status: Status::Running,
            ended_at: None,
            entries: 0,
            drawn: Vec::new(),
            rerolled: Vec::new(),
        }
    }

    fn member<'a>(id: &'a str, roles: &'a [String]) -> Member<'a> {
        Member {
            id,
            name: id,
            roles,
            is_bot: false,
        }
    }

    fn fill(g: &mut Giveaway, e: &mut Entrants, n: usize) {
        for i in 0..n {
            let id = format!("m{i}");
            g.enter(e, &member(&id, &[])).unwrap();
        }
    }

    #[test]
    fn entering_and_leaving() {
        let (mut g, mut e) = (giveaway(), Entrants::default());
        assert_eq!(g.enter(&mut e, &member("a", &[])), Ok(Entered::New));
        assert_eq!(g.enter(&mut e, &member("a", &[])), Ok(Entered::Already));
        assert_eq!(g.enter(&mut e, &member("b", &[])), Ok(Entered::New));
        assert_eq!(g.entries, 2);
        assert_eq!(g.leave(&mut e, "a"), Ok(true));
        assert_eq!(g.leave(&mut e, "a"), Ok(false));
        assert_eq!(g.entries, 1);
        let bot = Member {
            is_bot: true,
            ..member("bot", &[])
        };
        assert_eq!(g.enter(&mut e, &bot), Err(Refusal::Bot));
    }

    #[test]
    fn the_host_may_be_left_out() {
        let (mut g, mut e) = (giveaway(), Entrants::default());
        assert_eq!(g.enter(&mut e, &member("host", &[])), Ok(Entered::New));
        g.host_can_win = false;
        let mut e = Entrants::default();
        assert_eq!(g.enter(&mut e, &member("host", &[])), Err(Refusal::Host));
        // Even if they got in somehow, they are never drawn.
        e.0.insert("host".to_owned(), "Hana".to_owned());
        e.0.insert("a".to_owned(), "A".to_owned());
        let outcome = g.end(&e, 5000, &mut SplitMix64::new(1), |_| true);
        assert_eq!(outcome, Outcome::Won(vec!["a".to_owned()]));
    }

    #[test]
    fn a_role_is_required_when_set() {
        let (mut g, mut e) = (giveaway(), Entrants::default());
        g.role = Some("r1".to_owned());
        g.role_name = Some("Members".to_owned());
        let with = ["r0".to_owned(), "r1".to_owned()];
        let without = ["r0".to_owned()];
        assert_eq!(
            g.enter(&mut e, &member("a", &without)),
            Err(Refusal::MissingRole(Some("Members".to_owned())))
        );
        assert_eq!(g.enter(&mut e, &member("a", &with)), Ok(Entered::New));
        assert!(
            Refusal::MissingRole(Some("Members".to_owned()))
                .say()
                .contains("Members")
        );
    }

    #[test]
    fn a_full_giveaway_takes_nobody_more() {
        let (mut g, mut e) = (giveaway(), Entrants::default());
        fill(&mut g, &mut e, MAX_ENTRANTS);
        assert_eq!(g.enter(&mut e, &member("late", &[])), Err(Refusal::Full));
        assert_eq!(g.enter(&mut e, &member("m0", &[])), Ok(Entered::Already));
    }

    #[test]
    fn ending_draws_once_and_closes_entries() {
        let (mut g, mut e) = (giveaway(), Entrants::default());
        fill(&mut g, &mut e, 10);
        let outcome = g.end(&e, 5000, &mut SplitMix64::new(3), |_| true);
        let Outcome::Won(won) = outcome else {
            panic!("expected winners");
        };
        assert_eq!(won.len(), 2);
        assert_ne!(won[0], won[1]);
        assert_eq!(g.drawn, won);
        assert_eq!(g.status, Status::Ended);
        assert_eq!(g.ended_at, Some(5000));
        // Ending again draws nobody and changes nothing.
        assert_eq!(
            g.end(&e, 6000, &mut SplitMix64::new(4), |_| true),
            Outcome::Won(vec![])
        );
        assert_eq!(g.drawn, won);
        assert_eq!(g.ended_at, Some(5000));
        assert_eq!(g.enter(&mut e, &member("late", &[])), Err(Refusal::Closed));
        assert_eq!(g.leave(&mut e, "m1"), Err(Refusal::Closed));
    }

    #[test]
    fn ending_with_nobody_or_nobody_eligible() {
        let (mut g, e) = (giveaway(), Entrants::default());
        assert_eq!(
            g.end(&e, 5000, &mut SplitMix64::new(1), |_| true),
            Outcome::NoEntries
        );
        let (mut g, mut e) = (giveaway(), Entrants::default());
        fill(&mut g, &mut e, 3);
        assert_eq!(
            g.end(&e, 5000, &mut SplitMix64::new(1), |_| false),
            Outcome::NoneEligible
        );
        assert!(g.drawn.is_empty());
    }

    #[test]
    fn rerolls_draw_only_those_who_have_not_won() {
        let (mut g, mut e) = (giveaway(), Entrants::default());
        fill(&mut g, &mut e, 5);
        let mut rng = SplitMix64::new(11);
        assert_eq!(g.reroll(&e, 1, &mut rng, |_| true), Err(Refusal::Closed));
        g.end(&e, 5000, &mut rng, |_| true);
        let Ok(Outcome::Won(first)) = g.reroll(&e, 2, &mut rng, |_| true) else {
            panic!("expected a reroll");
        };
        assert_eq!(first.len(), 2);
        let Ok(Outcome::Won(last)) = g.reroll(&e, 5, &mut rng, |_| true) else {
            panic!("expected the last one");
        };
        assert_eq!(last.len(), 1);
        let mut all: Vec<&String> = g.won().collect();
        assert_eq!(all.len(), 5);
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 5, "someone won twice");
        assert_eq!(
            g.reroll(&e, 1, &mut rng, |_| true),
            Ok(Outcome::NoneEligible)
        );
    }

    #[test]
    fn the_card_is_edited_at_most_every_few_seconds() {
        assert_eq!(refresh(10_000, None, false), Refresh::Now);
        assert_eq!(refresh(10_000, Some(4_000), false), Refresh::Now);
        assert_eq!(refresh(10_000, Some(8_000), false), Refresh::After(3_000));
        assert_eq!(refresh(10_000, Some(10_000), false), Refresh::After(5_000));
        assert_eq!(refresh(10_000, Some(8_000), true), Refresh::Pending);
    }

    #[test]
    fn old_and_extra_ended_giveaways_are_forgotten() {
        let day = 86_400;
        let now = 100 * day;
        let mut all = Vec::new();
        for n in 1..=14u32 {
            let mut g = giveaway();
            g.number = n;
            g.status = Status::Ended;
            g.ended_at = Some(now - u64::from(14 - n) * 3600);
            all.push(g);
        }
        let mut running = giveaway();
        running.number = 15;
        all.push(running);
        let mut old = giveaway();
        old.number = 16;
        old.status = Status::Ended;
        old.ended_at = Some(now - 8 * day);
        all.push(old);
        let mut gone = to_forget(&all, now);
        gone.sort_unstable();
        // The newest 10 ended (5..=14) stay; 1..=4 are extra, 16 is too old; 15 runs.
        assert_eq!(gone, [1, 2, 3, 4, 16]);
    }

    #[test]
    fn prizes_are_one_trimmed_line() {
        assert_eq!(prize("  A   mug\nand a pen ").unwrap(), "A mug and a pen");
        assert!(prize("   ").is_err());
        assert!(prize(&"x".repeat(MAX_PRIZE_CHARS + 1)).is_err());
        assert!(prize(&"x".repeat(MAX_PRIZE_CHARS)).is_ok());
    }

    #[test]
    fn round_trips_through_json() {
        let (mut g, mut e) = (giveaway(), Entrants::default());
        fill(&mut g, &mut e, 4);
        g.role = Some("r".to_owned());
        g.role_name = Some("Members".to_owned());
        g.end(&e, 5000, &mut SplitMix64::new(5), |_| true);
        let back: Giveaway = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
        assert_eq!(back, g);
        let back: Entrants = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        assert_eq!(back, e);
        let json = String::from_utf8(serde_json::to_vec(&g).unwrap()).unwrap();
        assert!(json.contains("\"status\":\"ended\""), "{json}");
    }
}
