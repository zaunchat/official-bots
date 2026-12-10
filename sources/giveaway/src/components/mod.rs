//! The giveaway's buttons. Each file handles one kind, named by what its `custom_id` starts
//! with: `e:` enters, `l:` leaves. The rest of the id is the giveaway's number.

pub mod enter;
pub mod leave;

use zaun_bot::prelude::*;

use crate::Giveaways;

/// Runs the button a member clicked.
pub fn run(bot: &mut Giveaways, ctx: &Context, component: &ComponentData) {
    let id = component.custom_id.as_str();
    if let Some(number) = id.strip_prefix(enter::PREFIX).and_then(|n| n.parse().ok()) {
        enter::run(bot, ctx, number);
    } else if let Some(number) = id.strip_prefix(leave::PREFIX).and_then(|n| n.parse().ok()) {
        leave::run(bot, ctx, number);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_ids_read_back() {
        assert_eq!(enter::custom_id(7), "e:7");
        assert_eq!(leave::custom_id(12), "l:12");
        let n: Option<u32> = "e:7"
            .strip_prefix(enter::PREFIX)
            .and_then(|n| n.parse().ok());
        assert_eq!(n, Some(7));
    }
}
