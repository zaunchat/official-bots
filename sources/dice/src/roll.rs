//! Dice notation: reading it and rolling it, with the random numbers passed in (a seeded
//! [`Rng`] in tests) so results can be checked.

use zaun_bot::Rng;

/// The most dice one roll may throw, over all terms.
pub const MAX_DICE: u32 = 100;
/// The most sides a die may have.
pub const MAX_SIDES: u32 = 1000;
/// The largest flat modifier.
pub const MAX_MODIFIER: i64 = 10_000;
/// Rolls shown one by one; above this only the total is shown.
const SHOW_ROLLS: usize = 20;

/// One term of a roll: `NdM` (negative when subtracted) or a flat number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    /// `count` dice with `sides` sides; `negative` when the term is subtracted.
    Dice {
        count: u32,
        sides: u32,
        negative: bool,
    },
    /// A flat modifier.
    Flat(i64),
}

/// Parses notation like `2d6+1`, `d20`, `3d8 - 2 + 1d4`. Spaces are ignored and `D` works too.
///
/// # Errors
/// A sentence saying what is wrong, for the person who typed it.
pub fn parse(text: &str) -> Result<Vec<Term>, String> {
    let s: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase();
    if s.is_empty() {
        return Ok(vec![Term::Dice {
            count: 1,
            sides: 6,
            negative: false,
        }]);
    }
    let mut terms = Vec::new();
    let mut dice = 0u32;
    let mut rest = s.as_str();
    let mut negative = false;
    let mut first = true;
    while !rest.is_empty() {
        if !first || rest.starts_with(['+', '-']) {
            match rest.chars().next() {
                Some('+') => negative = false,
                Some('-') => negative = true,
                _ => return Err(format!("expected + or - before \"{rest}\"")),
            }
            rest = &rest[1..];
        }
        first = false;
        let end = rest.find(['+', '-']).unwrap_or(rest.len());
        let (term, tail) = rest.split_at(end);
        rest = tail;
        if term.is_empty() {
            return Err("a + or - needs something after it".to_owned());
        }
        if let Some((count, sides)) = term.split_once('d') {
            let count: u32 = if count.is_empty() {
                1
            } else {
                count
                    .parse()
                    .map_err(|_| format!("\"{count}\" is not a number of dice"))?
            };
            let sides: u32 = sides
                .parse()
                .map_err(|_| format!("\"{sides}\" is not a number of sides"))?;
            if count == 0 {
                return Err("roll at least one die".to_owned());
            }
            if !(2..=MAX_SIDES).contains(&sides) {
                return Err(format!("a die has 2 to {MAX_SIDES} sides"));
            }
            dice = dice.saturating_add(count);
            if dice > MAX_DICE {
                return Err(format!("at most {MAX_DICE} dice at once"));
            }
            terms.push(Term::Dice {
                count,
                sides,
                negative,
            });
        } else {
            let n: i64 = term
                .parse()
                .map_err(|_| format!("\"{term}\" is not dice (like 2d6) or a number"))?;
            if n > MAX_MODIFIER {
                return Err(format!("a modifier is at most {MAX_MODIFIER}"));
            }
            terms.push(Term::Flat(if negative { -n } else { n }));
        }
        if terms.len() > 20 {
            return Err("at most 20 terms".to_owned());
        }
    }
    if dice == 0 {
        return Err("add some dice, like 2d6".to_owned());
    }
    Ok(terms)
}

/// Rolls `terms` and returns the total and a line showing the work.
pub fn roll(terms: &[Term], rng: &mut Rng) -> (i64, String) {
    let mut total = 0i64;
    let mut parts = Vec::new();
    let mut shown = 0usize;
    for (i, term) in terms.iter().enumerate() {
        let sign = match term {
            Term::Dice { negative: true, .. } => "-",
            Term::Flat(n) if *n < 0 => "-",
            _ if i == 0 => "",
            _ => "+",
        };
        match term {
            Term::Dice {
                count,
                sides,
                negative,
            } => {
                let rolls: Vec<u64> = (0..*count)
                    .map(|_| rng.below(u64::from(*sides)) + 1)
                    .collect();
                let sum: i64 = rolls.iter().map(|r| *r as i64).sum();
                total += if *negative { -sum } else { sum };
                shown += rolls.len();
                let list = rolls
                    .iter()
                    .map(u64::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                parts.push(format!("{sign}{count}d{sides} [{list}]"));
            }
            Term::Flat(n) => {
                total += n;
                parts.push(format!("{sign}{}", n.abs()));
            }
        }
    }
    let work = if shown <= SHOW_ROLLS {
        parts.join(" ")
    } else {
        terms
            .iter()
            .enumerate()
            .map(|(i, t)| match t {
                Term::Dice {
                    count,
                    sides,
                    negative,
                } => {
                    format!(
                        "{}{count}d{sides}",
                        if *negative {
                            "-"
                        } else if i == 0 {
                            ""
                        } else {
                            "+"
                        }
                    )
                }
                Term::Flat(n) => format!("{}{}", if *n < 0 { "-" } else { "+" }, n.abs()),
            })
            .collect::<String>()
    };
    (total, work)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// The faces `dice` (`(count, sides)` each) show for `seed`, drawn as [`roll`] draws them.
    fn faces(seed: u64, dice: &[(u32, u32)]) -> Vec<u64> {
        let mut rng = Rng::seeded(seed);
        dice.iter()
            .flat_map(|&(count, sides)| vec![sides; count as usize])
            .map(|sides| rng.below(u64::from(sides)) + 1)
            .collect()
    }

    #[test]
    fn parses_common_notation() {
        assert_eq!(
            parse("").unwrap(),
            vec![Term::Dice {
                count: 1,
                sides: 6,
                negative: false
            }]
        );
        assert_eq!(
            parse("d20").unwrap(),
            vec![Term::Dice {
                count: 1,
                sides: 20,
                negative: false
            }]
        );
        assert_eq!(
            parse(" 2D6 + 1 - 1d4 ").unwrap(),
            vec![
                Term::Dice {
                    count: 2,
                    sides: 6,
                    negative: false
                },
                Term::Flat(1),
                Term::Dice {
                    count: 1,
                    sides: 4,
                    negative: true
                },
            ]
        );
    }

    #[test]
    fn refuses_bad_notation_with_a_reason() {
        for bad in [
            "2d1",
            "0d6",
            "101d6",
            "2d6+",
            "abc",
            "5",
            "2d6++1",
            "50d6+51d6",
            "2d6+99999",
        ] {
            assert!(parse(bad).is_err(), "{bad} should be refused");
        }
    }

    #[test]
    fn rolls_stay_in_range_and_add_up() {
        let terms = parse("3d6+2").unwrap();
        let (total, work) = roll(&terms, &mut Rng::seeded(0));
        let f = faces(0, &[(3, 6)]);
        assert_eq!(total, f.iter().sum::<u64>() as i64 + 2);
        assert_eq!(work, format!("3d6 [{}, {}, {}] +2", f[0], f[1], f[2]));
        let (total, work) = roll(&parse("30d6").unwrap(), &mut Rng::seeded(0));
        assert!((30..=180).contains(&total));
        assert_eq!(work, "30d6");
    }

    #[test]
    fn subtracted_dice_and_negative_flats() {
        let (total, work) = roll(&parse("1d6-1d6-3").unwrap(), &mut Rng::seeded(5));
        let f = faces(5, &[(1, 6), (1, 6)]);
        assert_eq!(total, f[0] as i64 - f[1] as i64 - 3);
        assert_eq!(work, format!("1d6 [{}] -1d6 [{}] -3", f[0], f[1]));
    }

    #[test]
    fn every_face_comes_up_and_none_outside() {
        let mut rng = Rng::seeded(1);
        let mut seen = [0u32; 20];
        for _ in 0..2000 {
            let (total, _) = roll(&parse("d20").unwrap(), &mut rng);
            assert!((1..=20).contains(&total), "{total}");
            seen[total as usize - 1] += 1;
        }
        // 100 expected each; a uniform die stays well inside this.
        assert!(seen.iter().all(|n| (50..=150).contains(n)), "{seen:?}");
    }
}
