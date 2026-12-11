//! Uploading the captcha picture. The SDK's objects have no upload, so this is the one call
//! through `zaun_bot::raw` (capability `attachments`); natively (tests) it is recorded instead.

use zaun_bot::types::{HostError, Id};

/// Uploads `bytes` as file `name` for the bot's next message in `channel`; the attachment id.
///
/// # Errors
/// The host's refusal.
#[cfg(target_arch = "wasm32")]
pub fn file(channel: &str, name: &str, mime: &str, bytes: &[u8]) -> Result<Id, HostError> {
    zaun_bot::raw::messages::upload(channel, name, mime, bytes)
}

#[cfg(not(target_arch = "wasm32"))]
std::thread_local! {
    static UPLOADS: std::cell::RefCell<Vec<(String, String, usize)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static REFUSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Natively: records the upload and answers the id `UP<n>`.
///
/// # Errors
/// `NOT_GRANTED` when a test called [`refuse`].
#[cfg(not(target_arch = "wasm32"))]
pub fn file(channel: &str, name: &str, _mime: &str, bytes: &[u8]) -> Result<Id, HostError> {
    if REFUSE.with(std::cell::Cell::get) {
        return Err(HostError {
            code: "NOT_GRANTED".to_owned(),
            detail: None,
            retry_after_ms: None,
        });
    }
    UPLOADS.with_borrow_mut(|u| {
        u.push((channel.to_owned(), name.to_owned(), bytes.len()));
        Ok(format!("UP{}", u.len()))
    })
}

/// Natively: the uploads made since the last call (channel, name, size).
#[cfg(test)]
#[must_use]
pub fn taken() -> Vec<(String, String, usize)> {
    UPLOADS.with_borrow_mut(std::mem::take)
}

/// Natively: whether uploads are refused from now on.
#[cfg(test)]
pub fn refuse(on: bool) {
    REFUSE.with(|r| r.set(on));
}
