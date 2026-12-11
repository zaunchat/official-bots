//! The bot's sentences that are more than a line: what a press or pick did, and the host's
//! refusals of a role change in plain words.

use zaun_bot::types::HostError;

/// "Added Blue and Green, removed Red." or "Nothing changed."
#[must_use]
pub fn summary(added: &[String], removed: &[String]) -> String {
    let list = |names: &[String]| match names {
        [] => String::new(),
        [one] => format!("**{one}**"),
        [rest @ .., last] => format!(
            "{} and **{last}**",
            rest.iter()
                .map(|n| format!("**{n}**"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    match (added.is_empty(), removed.is_empty()) {
        (true, true) => "Nothing changed.".to_owned(),
        (false, true) => format!("Added {}.", list(added)),
        (true, false) => format!("Removed {}.", list(removed)),
        (false, false) => format!("Added {}, removed {}.", list(added), list(removed)),
    }
}

/// Why the host refused to give or take role `name`.
#[must_use]
pub fn refused(verb: &str, name: &str, e: &HostError) -> String {
    let why = match e.code.as_str() {
        "FORBIDDEN" => {
            "I need Manage Roles, and my own role must be above it in the role list".to_owned()
        }
        "NOT_FOUND" => "it no longer exists".to_owned(),
        "RATE_LIMITED" | "BUSY" => "too many changes at once; try again in a moment".to_owned(),
        code => format!("the host said {code}"),
    };
    format!("I couldn't {verb} **{name}**: {why}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_owned()).collect()
    }

    #[test]
    fn summaries() {
        assert_eq!(summary(&[], &[]), "Nothing changed.");
        assert_eq!(summary(&s(&["Blue"]), &[]), "Added **Blue**.");
        assert_eq!(
            summary(&s(&["Blue"]), &s(&["Red"])),
            "Added **Blue**, removed **Red**."
        );
        assert_eq!(
            summary(&[], &s(&["A", "B", "C"])),
            "Removed **A**, **B** and **C**."
        );
    }

    #[test]
    fn refusals() {
        let e = HostError {
            code: "FORBIDDEN".to_owned(),
            detail: None,
            retry_after_ms: None,
        };
        assert!(refused("give you", "Blue", &e).contains("my own role must be above it"));
    }
}
