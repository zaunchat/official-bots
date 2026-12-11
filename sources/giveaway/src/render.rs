//! How a giveaway looks: its card (an embed with the **Enter** button while it runs), the
//! announcements of its winners, and the answers members read.

use zaun_bot::prelude::*;
use zaun_bot::text::plural;

use crate::components::{enter, leave};
use crate::duration;
use crate::model::{Entrants, Giveaway, Outcome};

/// Embed colours: gold while it runs, a quiet grey once over.
const RUNNING_COLOR: u32 = 0xf2a900;
const OVER_COLOR: u32 = 0x868e96;

/// `1 entry`, `3 entries`.
fn entries(n: usize) -> String {
    plural(n, "entry", "entries")
}

/// `1 winner`, `3 winners`.
pub fn winners(n: usize) -> String {
    plural(n, "winner", "winners")
}

/// The names of `ids`, as they entered (or a mention, for one not in `entrants`).
fn names<'a>(ids: impl IntoIterator<Item = &'a String>, entrants: &Entrants) -> String {
    ids.into_iter()
        .map(|id| {
            entrants
                .0
                .get(id)
                .map_or_else(|| mention::member(id), |name| format!("**{name}**"))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The card of a running giveaway, `now` being Unix seconds.
pub fn card(g: &Giveaway, now: u64) -> CreateMessage {
    let mut lines = vec![
        "Press **Enter** to take part. Winners are drawn at random when it ends.".to_owned(),
        String::new(),
        format!(
            "**Ends:** {}",
            duration::until(g.ends_at.saturating_sub(now))
        ),
        format!("**Winners:** {}", g.winners),
        format!("**Entries:** {}", g.entries),
        format!("**Hosted by:** {}", g.host_name),
    ];
    if g.role.is_some() {
        lines.push(format!(
            "**Only for:** members with the {} role",
            g.role_name
                .as_deref()
                .map_or_else(|| "chosen".to_owned(), |n| format!("**{n}**"))
        ));
    }
    let embed = CreateEmbed::new()
        .title(format!("🎁 {}", g.prize))
        .description(lines.join("\n"))
        .footer(format!("Giveaway #{} · ends", g.number))
        .timestamp(g.ends_at.saturating_mul(1000))
        .color(RUNNING_COLOR);
    CreateMessage::new()
        .embed(embed)
        .row(CreateActionRow::buttons([CreateButton::success(
            enter::custom_id(g.number),
            "Enter",
        )
        .emoji("🎉")]))
}

/// The card of an ended giveaway: who won, and no button.
pub fn ended_card(g: &Giveaway, entrants: &Entrants) -> CreateMessage {
    let mut lines = Vec::new();
    if g.drawn.is_empty() && g.rerolled.is_empty() {
        lines.push(if g.entries == 0 {
            "Nobody entered, so there is no winner.".to_owned()
        } else {
            "Nobody who entered could win, so there is no winner.".to_owned()
        });
    } else {
        lines.push(format!("**Winners:** {}", names(&g.drawn, entrants)));
        if !g.rerolled.is_empty() {
            lines.push(format!("**Rerolled:** {}", names(&g.rerolled, entrants)));
        }
    }
    lines.push(format!("**Entries:** {}", g.entries));
    lines.push(format!("**Hosted by:** {}", g.host_name));
    let embed = CreateEmbed::new()
        .title(format!("🎁 {} · Ended", g.prize))
        .description(lines.join("\n"))
        .footer(format!("Giveaway #{} · ended", g.number))
        .timestamp(g.ended_at.unwrap_or(g.ends_at).saturating_mul(1000))
        .color(OVER_COLOR);
    CreateMessage::new().embed(embed)
}

/// The card of a cancelled giveaway.
pub fn cancelled_card(g: &Giveaway, by: &str) -> CreateMessage {
    let embed = CreateEmbed::new()
        .title(format!("🎁 {} · Cancelled", g.prize))
        .description(format!(
            "{by} cancelled this giveaway. Nobody wins, and the entries are deleted."
        ))
        .footer(format!("Giveaway #{} · cancelled", g.number))
        .color(OVER_COLOR);
    CreateMessage::new().embed(embed)
}

/// The message in the channel when a giveaway ends: the winners, mentioned, or why nobody won.
pub fn announcement(g: &Giveaway, outcome: &Outcome) -> CreateMessage {
    match outcome {
        Outcome::Won(won) => {
            let who = won
                .iter()
                .map(|m| mention::member(m))
                .collect::<Vec<_>>()
                .join(", ");
            let short = if won.len() < usize::from(g.winners) {
                format!(
                    " ({} of the {} planned: not enough eligible entries)",
                    winners(won.len()),
                    g.winners
                )
            } else {
                String::new()
            };
            CreateMessage::new()
                .content(format!(
                    "🎉 Congratulations {who}! You won **{}** (giveaway #{}, hosted by {}){short}.",
                    g.prize, g.number, g.host_name
                ))
                .mention_members(won.iter().cloned())
        }
        Outcome::NoEntries => CreateMessage::new().content(format!(
            "Giveaway #{} for **{}** has ended. Nobody entered, so there is no winner.",
            g.number, g.prize
        )),
        Outcome::NoneEligible => CreateMessage::new().content(format!(
            "Giveaway #{} for **{}** has ended. Nobody who entered could win (they left, or no \
             longer have the role), so there is no winner.",
            g.number, g.prize
        )),
    }
}

/// The message in the channel after `/giveaway reroll`.
pub fn reroll_announcement(g: &Giveaway, won: &[String]) -> CreateMessage {
    let who = won
        .iter()
        .map(|m| mention::member(m))
        .collect::<Vec<_>>()
        .join(", ");
    let new = if won.len() == 1 {
        "a new winner"
    } else {
        "new winners"
    };
    CreateMessage::new()
        .content(format!(
            "🎉 Giveaway #{} for **{}** has {new}: congratulations {who}!",
            g.number, g.prize
        ))
        .mention_members(won.iter().cloned())
}

/// The answer to **Enter**, only for whoever pressed it, with a button to leave again.
pub fn entered(g: &Giveaway, already: bool) -> CreateMessage {
    let text = if already {
        format!(
            "You're already in giveaway #{} for **{}**. Good luck!",
            g.number, g.prize
        )
    } else {
        format!(
            "🎉 You're in giveaway #{} for **{}** ({}). Good luck!",
            g.number,
            g.prize,
            entries(g.entries)
        )
    };
    CreateMessage::new()
        .content(text)
        .row(CreateActionRow::buttons([CreateButton::secondary(
            leave::custom_id(g.number),
            "Leave giveaway",
        )]))
        .ephemeral(true)
}

/// One line of `/giveaway list` and of the `id` suggestions.
pub fn line(g: &Giveaway, now: u64) -> String {
    let when = if g.is_running() {
        format!("ends {}", duration::until(g.ends_at.saturating_sub(now)))
    } else {
        "ended".to_owned()
    };
    let place = g
        .channel_name
        .as_deref()
        .map(|c| format!(" · #{c}"))
        .unwrap_or_default();
    format!(
        "#{} · {} · {}{place} · {when} · {}",
        g.number,
        g.prize,
        winners(usize::from(g.winners)),
        entries(g.entries)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_naturally() {
        assert_eq!(entries(0), "0 entries");
        assert_eq!(entries(1), "1 entry");
        assert_eq!(winners(1), "1 winner");
        assert_eq!(winners(3), "3 winners");
    }
}
