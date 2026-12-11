//! The buttons and the form. Each file handles one kind, named by what its `custom_id` starts
//! with: `v` (**Verify** on the panel), `a` (**Another kind of challenge**), `c:<member>`
//! (**Enter the code** under a picture), `p:<member>:<thing>` (a picture-pick button), and the
//! form `m:<member>` (the code or the answer to the question). A challenge's ids carry the
//! member it is for, and only that member may answer it. The router (`commands::router`) hands
//! each to its file by the name before the first `:`.

pub mod answer;
pub mod code;
pub mod other;
pub mod pick;
pub mod verify;

/// The member id after a challenge's name.
fn owner(mut args: zaun_bot::custom_id::Args<'_>) -> Option<&str> {
    args.next().filter(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zaun_bot::custom_id;

    #[test]
    fn custom_ids_read_back() {
        assert_eq!(code::custom_id("M1"), "c:M1");
        assert_eq!(pick::custom_id("M1", "Apple"), "p:M1:Apple");
        assert_eq!(answer::custom_id("M1"), "m:M1");
        let (name, args) = custom_id::split("c:M1");
        assert_eq!((name, owner(args)), (code::NAME, Some("M1")));
        let (name, mut args) = custom_id::split("p:M1:Apple");
        assert_eq!(name, pick::NAME);
        assert_eq!((args.next(), args.next()), (Some("M1"), Some("Apple")));
        assert_eq!(owner(custom_id::split("c:").1), None);
        assert_eq!(owner(custom_id::split("c").1), None);
    }
}
