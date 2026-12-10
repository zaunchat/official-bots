//! The giveaway's buttons. Each file handles one kind, named by what its `custom_id` starts
//! with: `e:` enters, `l:` leaves. The rest of the id is the giveaway's number. The router
//! (`commands::router`) hands each click to its file by the name before the `:`.

pub mod enter;
pub mod leave;

/// The giveaway number after a button's name, as the ids were always read: all of the rest,
/// as a number (an id that isn't one does nothing).
fn number(mut args: zaun_bot::custom_id::Args<'_>) -> Option<u32> {
    args.rest()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zaun_bot::custom_id;

    #[test]
    fn custom_ids_read_back() {
        assert_eq!(enter::custom_id(7), "e:7");
        assert_eq!(leave::custom_id(12), "l:12");
        let (name, args) = custom_id::split("e:7");
        assert_eq!((name, number(args)), (enter::NAME, Some(7)));
        let (name, args) = custom_id::split("l:12");
        assert_eq!((name, number(args)), (leave::NAME, Some(12)));
        // Ids the bot never made stay unanswered, as before.
        assert_eq!(number(custom_id::split("e:7:1").1), None);
        assert_eq!(number(custom_id::split("e:").1), None);
        assert_eq!(number(custom_id::split("e").1), None);
    }
}
