//! Turning a recitation's MP3 into the Opus packets a voice channel plays. The host plays
//! Opus only and has no encoder, and quran.com's recitations are MP3, so the bot decodes
//! (nanomp3), resamples to 48 kHz mono and encodes (opus-pure) itself, a few seconds at a
//! time as the host asks for more. No host calls here.

use std::io::Cursor;

use opus_pure::{Application, MAX_PACKET_BYTES, OpusEncoder};

/// The rate Opus packets are made at.
pub const RATE: u32 = 48_000;
/// Samples in one 20 ms packet at [`RATE`].
pub const FRAME: usize = 960;
/// The encoder's bitrate: plenty for one voice.
const BITRATE: i32 = 64_000;

/// A new encoder for a recitation: 48 kHz, mono, tuned for audio rather than calls.
///
/// # Errors
/// The codec's refusal (never for these settings).
pub fn encoder() -> Result<OpusEncoder, String> {
    let rate = i32::try_from(RATE).unwrap_or(48_000);
    let mut e = OpusEncoder::new(rate, 1, Application::Audio).map_err(|e| e.to_string())?;
    e.bitrate_bps = BITRATE;
    Ok(e)
}

/// Linear resampling to [`RATE`], a chunk at a time.
#[derive(Debug, Clone)]
pub struct Resampler {
    /// Input samples per output sample.
    step: f64,
    /// Where the next output sample falls, in input samples from the current chunk's start
    /// (−1 is the previous chunk's last sample).
    pos: f64,
    /// The previous chunk's last sample.
    last: f32,
}

impl Resampler {
    /// From `rate` Hz to [`RATE`].
    #[must_use]
    pub fn new(rate: u32) -> Self {
        Self {
            step: f64::from(rate.max(1)) / f64::from(RATE),
            pos: 0.0,
            last: 0.0,
        }
    }

    /// Resamples `input`, appending to `out`.
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let Some(&end) = input.last() else { return };
        #[allow(clippy::cast_precision_loss)] // chunks are a few thousand samples
        let n = input.len() as f64;
        let at = |i: isize| -> f32 {
            if i < 0 {
                self.last
            } else {
                input.get(i.unsigned_abs()).copied().unwrap_or(end)
            }
        };
        while self.pos <= n - 1.0 {
            let base = self.pos.floor();
            #[allow(clippy::cast_possible_truncation)] // −1 ≤ base < n
            let i = base as isize;
            #[allow(clippy::cast_possible_truncation)]
            let f = (self.pos - base) as f32;
            let (a, b) = (at(i), at(i + 1));
            out.push(a + (b - a) * f);
            self.pos += self.step;
        }
        self.pos -= n;
        self.last = end;
    }
}

/// One aya's MP3, being turned into Opus packets.
pub struct Transcoder {
    reader: nanomp3::Reader<Cursor<Vec<u8>>, f32>,
    resampler: Option<Resampler>,
    decoded: Vec<f32>,
    pending: Vec<f32>,
    finished: bool,
}

impl Transcoder {
    /// Starts on an MP3 file's bytes.
    ///
    /// # Errors
    /// When the bytes are not MPEG audio.
    pub fn new(mp3: Vec<u8>) -> Result<Self, String> {
        let reader = nanomp3::Reader::new(Cursor::new(mp3)).map_err(|e| format!("{e:?}"))?;
        Ok(Self {
            reader,
            resampler: None,
            decoded: vec![0.0; 1152 * 2 * 4],
            pending: Vec::new(),
            finished: false,
        })
    }

    /// Whether every packet has been made.
    #[must_use]
    pub fn finished(&self) -> bool {
        self.finished && self.pending.is_empty()
    }

    /// Up to `max` packets of 20 ms, made with `encoder`; fewer once the file ends (the last
    /// one is padded with silence).
    ///
    /// # Errors
    /// A file that stops decoding, or the encoder's refusal.
    pub fn packets(
        &mut self,
        encoder: &mut OpusEncoder,
        max: usize,
    ) -> Result<Vec<Vec<u8>>, String> {
        let mut out = Vec::new();
        let mut buf = vec![0u8; MAX_PACKET_BYTES];
        while out.len() < max {
            while self.pending.len() < FRAME && !self.finished {
                self.decode_some()?;
            }
            if self.pending.is_empty() {
                break;
            }
            if self.pending.len() < FRAME {
                self.pending.resize(FRAME, 0.0);
            }
            let frame: Vec<f32> = self.pending.drain(..FRAME).collect();
            let n = encoder
                .encode(&frame, FRAME, &mut buf)
                .map_err(|e| e.to_string())?;
            out.push(buf[..n].to_vec());
        }
        Ok(out)
    }

    /// Decodes the next MP3 frames into mono samples at [`RATE`].
    fn decode_some(&mut self) -> Result<(), String> {
        let n = self
            .reader
            .read(&mut self.decoded)
            .map_err(|e| format!("{e:?}"))?;
        if n == 0 {
            self.finished = true;
            return Ok(());
        }
        let channels = self.reader.channels().map_or(1, |c| c as usize).max(1);
        let rate = self.reader.sample_rate();
        let resampler = self.resampler.get_or_insert_with(|| Resampler::new(rate));
        #[allow(clippy::cast_precision_loss)]
        let mono: Vec<f32> = self.decoded[..n]
            .chunks(channels)
            .map(|f| f.iter().sum::<f32>() / channels as f32)
            .collect();
        resampler.push(&mono, &mut self.pending);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// One second of a 440 Hz tone, 44.1 kHz stereo, 64 kbps: made for these tests with
    /// `ffmpeg -f lavfi -i sine=frequency=440:duration=1 -ac 2 -b:a 64k tone.mp3`.
    const TONE: &[u8] = include_bytes!("../tests/tone.mp3");

    #[test]
    fn resampling_keeps_the_length_and_the_signal() {
        let mut r = Resampler::new(44_100);
        let mut out = Vec::new();
        let ramp: Vec<f32> = (0..44_100).map(|i| i as f32 / 44_100.0).collect();
        for chunk in ramp.chunks(1000) {
            r.push(chunk, &mut out);
        }
        assert!((out.len() as i64 - 48_000).abs() <= 2, "{}", out.len());
        // A ramp stays a ramp, across chunk edges too.
        for w in out.windows(2) {
            assert!(w[1] >= w[0]);
        }
        let mut same = Resampler::new(48_000);
        let mut o = Vec::new();
        same.push(&[0.1, 0.2, 0.3], &mut o);
        assert_eq!(o, [0.1, 0.2, 0.3]);
    }

    #[test]
    fn an_mp3_becomes_20_ms_opus_packets() {
        let mut enc = encoder().unwrap();
        let mut t = Transcoder::new(TONE.to_vec()).unwrap();
        let mut packets = Vec::new();
        while !t.finished() {
            let batch = t.packets(&mut enc, 10).unwrap();
            assert!(batch.len() <= 10);
            if batch.is_empty() {
                break;
            }
            packets.extend(batch);
        }
        // One second is 50 packets of 20 ms (give or take the decoder's padding).
        assert!((49..=53).contains(&packets.len()), "{}", packets.len());
        assert!(
            packets
                .iter()
                .all(|p| !p.is_empty() && p.len() <= MAX_PACKET_BYTES)
        );
        for p in &packets {
            assert_eq!(opus_pure::packet::samples_48k(p).unwrap(), FRAME);
        }
        // And they decode back to sound.
        let mut dec = opus_pure::OpusDecoder::new(48_000, 1).unwrap();
        let mut pcm = vec![0f32; FRAME];
        let mut energy = 0.0;
        for p in &packets[10..20] {
            let n = dec.decode(p, FRAME, &mut pcm).unwrap();
            energy += pcm[..n].iter().map(|s| s * s).sum::<f32>();
        }
        assert!(energy > 1.0, "{energy}");
    }

    #[test]
    fn bytes_that_are_not_mp3_are_refused_or_end_at_once() {
        match Transcoder::new(b"not an mp3 at all".to_vec()) {
            Err(_) => {}
            Ok(mut t) => {
                let mut enc = encoder().unwrap();
                assert!(t.packets(&mut enc, 5).unwrap_or_default().is_empty());
            }
        }
    }
}
