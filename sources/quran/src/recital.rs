//! A recitation in progress: the ayat still to recite, and the audio stream they are fed into.
//! Each aya's recording is fetched from quran.com when the one before it ends, turned into
//! Opus (`recite.rs`) and written to the voice channel a couple of seconds ahead.

use std::collections::HashMap;

use opus_pure::OpusEncoder;
use zaun_bot::types::HostError;

use crate::api;
use crate::find::Ref;
use crate::recite::Transcoder;

/// Ask for more audio when less than this is buffered.
pub const LOW_WATER_MS: u32 = 1500;
/// Fill the buffer up to about this much (the host takes at most 3 s).
const FILL_MS: u32 = 2400;
/// Packets written at a time: 200 ms.
const BATCH: usize = 10;

trait AudioOutput {
    fn buffered_ms(&mut self) -> u32;
    fn write(&mut self, packets: &[Vec<u8>]) -> Result<u32, HostError>;
    fn close(&mut self);
}

struct HostAudio;

impl AudioOutput for HostAudio {
    fn buffered_ms(&mut self) -> u32 {
        zaun_bot::Audio::buffered_ms()
    }

    fn write(&mut self, packets: &[Vec<u8>]) -> Result<u32, HostError> {
        zaun_bot::Audio::write_opus(packets)
    }

    fn close(&mut self) {
        zaun_bot::Audio::close(true);
    }
}

/// A recitation in progress.
pub struct Recital {
    reciter: u32,
    sura: u16,
    /// The next aya to load, and the last one to recite.
    next: u16,
    last: u16,
    current: Option<Transcoder>,
    encoder: OpusEncoder,
    /// Encoded once, kept until the host accepts the whole batch. BUSY accepts none.
    pending: Vec<Vec<u8>>,
    /// Audio addresses by page of 50 ayat.
    pages: HashMap<u16, Vec<(u16, String)>>,
    /// The audio stream is closing once what is buffered has played.
    pub closing: bool,
}

impl Recital {
    /// A recitation of `range` by `reciter`; nothing is loaded until [`Recital::fill`].
    pub fn new(reciter: u32, range: Ref, encoder: OpusEncoder) -> Self {
        Recital {
            reciter,
            sura: range.sura,
            next: range.from,
            last: range.to,
            current: None,
            encoder,
            pending: Vec::new(),
            pages: HashMap::new(),
            closing: false,
        }
    }

    /// The address of aya `n`'s recording.
    fn url(&mut self, n: u16) -> Result<String, String> {
        let page = (n - 1) / api::PAGE_MAX + 1;
        if !self.pages.contains_key(&page) {
            let list = api::audio_page(self.reciter, self.sura, page).map_err(|e| e.say())?;
            self.pages.insert(page, list);
        }
        self.pages
            .get(&page)
            .and_then(|list| list.iter().find(|(a, _)| *a == n))
            .map(|(_, u)| u.clone())
            .ok_or_else(|| {
                format!(
                    "quran.com has no recording of {}:{n} by this reciter",
                    self.sura
                )
            })
    }

    /// Writes audio until about [`FILL_MS`] is buffered, loading the next ayat as each one
    /// ends; closes the stream after the last one.
    ///
    /// # Errors
    /// Why the recitation can't go on (a recording that couldn't be fetched or read, or the
    /// stream refused the audio). A full buffer (`BUSY`) waits for the next `AudioLow`;
    /// its refused batch stays queued here until accepted.
    pub fn fill(&mut self) -> Result<(), String> {
        self.fill_into(&mut HostAudio)
    }

    fn fill_into(&mut self, output: &mut impl AudioOutput) -> Result<(), String> {
        if self.closing {
            return Ok(());
        }
        loop {
            // AudioLow may have waited behind an earlier fill. Read the current buffer,
            // rather than adding another batch to audio that is already sufficiently full.
            if output.buffered_ms() >= FILL_MS {
                return Ok(());
            }
            if !self.pending.is_empty() {
                match output.write(&self.pending) {
                    Ok(buffered) => {
                        self.pending.clear();
                        if buffered >= FILL_MS {
                            return Ok(());
                        }
                    }
                    // The buffer is bounded: let it play and retry these exact packets on
                    // AudioLow. Advancing the transcoder here would skip audible content.
                    Err(e) if e.code == "BUSY" => return Ok(()),
                    Err(e) => return Err(e.code),
                }
                continue;
            }
            if self.current.as_ref().is_none_or(Transcoder::finished) {
                if self.next > self.last {
                    self.closing = true;
                    output.close();
                    return Ok(());
                }
                let n = self.next;
                let url = self.url(n)?;
                let bytes = api::audio(&url).map_err(|e| e.say())?;
                self.current =
                    Some(Transcoder::new(bytes).map_err(|e| format!("{}:{n}: {e}", self.sura))?);
                self.next += 1;
            }
            let Some(t) = self.current.as_mut() else {
                continue;
            };
            self.pending = t.packets(&mut self.encoder, BATCH)?;
        }
    }
}

#[cfg(test)]
#[path = "recital_tests.rs"]
mod tests;
