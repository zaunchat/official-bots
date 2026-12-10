//! Drawing winners: uniformly at random, without repeats, skipping whoever can't win. No host
//! calls here; the randomness is passed in (the SDK's [`Rng`]: seeded from the host for real
//! draws, from a fixed seed in the tests).

use zaun_bot::Rng;

/// Picks up to `count` of `pool` at random, each at most once, skipping those `eligible`
/// refuses. The pool is shuffled lazily (a partial Fisher–Yates) and taken in that order, so
/// every set of `count` eligible members is equally likely, and `eligible` is asked only about
/// the candidates actually reached.
pub fn pick(
    pool: &[&str],
    count: usize,
    rng: &mut Rng,
    mut eligible: impl FnMut(&str) -> bool,
) -> Vec<String> {
    let mut order: Vec<usize> = (0..pool.len()).collect();
    let mut won = Vec::new();
    for i in 0..order.len() {
        if won.len() >= count {
            break;
        }
        let rest = (order.len() - i) as u64;
        let j = i + usize::try_from(rng.below(rest)).unwrap_or(0);
        order.swap(i, j);
        let Some(candidate) = order.get(i).and_then(|&k| pool.get(k)) else {
            continue;
        };
        if eligible(candidate) {
            won.push((*candidate).to_owned());
        }
    }
    won
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("m{i}")).collect()
    }

    #[test]
    fn a_seed_always_draws_the_same() {
        let names = pool(50);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let a = pick(&refs, 3, &mut Rng::seeded(42), |_| true);
        let b = pick(&refs, 3, &mut Rng::seeded(42), |_| true);
        let c = pick(&refs, 3, &mut Rng::seeded(43), |_| true);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.len(), 3);
    }

    #[test]
    fn never_the_same_member_twice() {
        let names = pool(30);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        for seed in 0..200 {
            let mut won = pick(&refs, 20, &mut Rng::seeded(seed), |_| true);
            assert_eq!(won.len(), 20);
            won.sort();
            won.dedup();
            assert_eq!(won.len(), 20, "seed {seed} drew someone twice");
        }
    }

    #[test]
    fn fewer_entrants_than_winners_all_win() {
        let names = pool(3);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut won = pick(&refs, 10, &mut Rng::seeded(7), |_| true);
        won.sort();
        assert_eq!(won, ["m0", "m1", "m2"]);
        assert!(pick(&[], 5, &mut Rng::seeded(7), |_| true).is_empty());
        assert!(pick(&refs, 0, &mut Rng::seeded(7), |_| true).is_empty());
    }

    #[test]
    fn skips_whoever_cannot_win_and_asks_only_as_needed() {
        let names = pool(10);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        for seed in 0..100 {
            let mut asked = 0;
            let won = pick(&refs, 2, &mut Rng::seeded(seed), |m| {
                asked += 1;
                m != "m3" && m != "m7"
            });
            assert_eq!(won.len(), 2);
            assert!(!won.iter().any(|m| m == "m3" || m == "m7"));
            assert!(
                asked <= 4,
                "asked {asked} times for 2 winners with 2 refusals"
            );
        }
        assert!(pick(&refs, 3, &mut Rng::seeded(1), |_| false).is_empty());
    }

    #[test]
    fn every_entrant_is_equally_likely() {
        // 5 entrants, 2 winners, 50 000 draws: each should win 2/5 of the time (20 000).
        let names = pool(5);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut rng = Rng::seeded(2026);
        let mut wins = [0u32; 5];
        for _ in 0..50_000 {
            for m in pick(&refs, 2, &mut rng, |_| true) {
                let i: usize = m.trim_start_matches('m').parse().unwrap_or(99);
                if let Some(w) = wins.get_mut(i) {
                    *w += 1;
                }
            }
        }
        for (i, w) in wins.iter().enumerate() {
            assert!((19_400..=20_600).contains(w), "m{i} won {w} times");
        }
    }

    #[test]
    fn below_stays_in_range() {
        let mut rng = Rng::seeded(9);
        for n in [1u64, 2, 3, 7, 1000, u64::MAX] {
            for _ in 0..1000 {
                assert!(rng.below(n) < n.max(1));
            }
        }
        assert_eq!(rng.below(0), 0);
    }
}
