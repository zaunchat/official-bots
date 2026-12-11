//! The time now, in Unix milliseconds. Tests set it.

#[cfg(test)]
std::thread_local! {
    static NOW: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// The time now (Unix ms): the host's clock, or the one a test set.
#[must_use]
pub fn now_ms() -> u64 {
    #[cfg(test)]
    if let Some(t) = NOW.with(std::cell::Cell::get) {
        return t;
    }
    zaun_bot::time::now_ms()
}

/// Sets the time tests see.
#[cfg(test)]
pub fn set(ms: u64) {
    NOW.with(|n| n.set(Some(ms)));
}
