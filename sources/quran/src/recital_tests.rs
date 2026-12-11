#![allow(clippy::unwrap_used)]

use super::*;
use crate::recite;

const TONE: &[u8] = include_bytes!("../tests/tone.mp3");

#[derive(Default)]
struct Output {
    buffered: u32,
    accepted: Vec<Vec<u8>>,
    attempts: Vec<Vec<Vec<u8>>>,
    refusal: Option<&'static str>,
    closed: bool,
}

impl AudioOutput for Output {
    fn buffered_ms(&mut self) -> u32 {
        self.buffered
    }

    fn write(&mut self, packets: &[Vec<u8>]) -> Result<u32, HostError> {
        self.attempts.push(packets.to_vec());
        if let Some(code) = self.refusal.take() {
            return Err(HostError {
                code: code.to_owned(),
                detail: None,
                retry_after_ms: Some(200),
            });
        }
        self.accepted.extend_from_slice(packets);
        self.buffered += u32::try_from(packets.len()).unwrap() * 20;
        assert!(self.buffered <= 3000, "the host's buffer must not overflow");
        Ok(self.buffered)
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

fn recital() -> Recital {
    let mut r = Recital::new(
        2,
        Ref {
            sura: 2,
            from: 1,
            to: 1,
        },
        recite::encoder().unwrap(),
    );
    // Already fetched one aya: the real transcoder runs, with no HTTP or WASM imports.
    r.current = Some(Transcoder::new(TONE.to_vec()).unwrap());
    r.next = 2;
    r
}

#[test]
fn delayed_low_notice_does_not_add_audio_to_a_full_buffer() {
    let mut r = recital();
    let mut output = Output {
        buffered: 2900,
        ..Output::default()
    };
    r.fill_into(&mut output).unwrap();
    assert!(output.attempts.is_empty());
    assert!(!output.closed);
    assert!(!r.closing);
    output.buffered = 0;
    r.fill_into(&mut output).unwrap();
    assert!(!output.accepted.is_empty());
    assert!(output.closed);
}

#[test]
fn busy_retries_the_exact_batch_without_skipping_or_repeating_audio() {
    let mut expected = recital();
    let mut clean = Output::default();
    expected.fill_into(&mut clean).unwrap();

    let mut r = recital();
    let mut output = Output {
        refusal: Some("BUSY"),
        ..Output::default()
    };
    r.fill_into(&mut output).unwrap();
    assert!(output.accepted.is_empty());
    assert_eq!(output.attempts.len(), 1);
    assert!(!output.closed);
    assert!(!r.closing);
    r.fill_into(&mut output).unwrap();
    assert_eq!(output.attempts[0], output.attempts[1]);
    assert_eq!(output.accepted, clean.accepted);
    assert!(output.closed);
    assert!(r.closing);
}

#[test]
fn busy_on_the_final_batch_does_not_close_before_it_is_accepted() {
    let mut r = recital();
    r.current = None;
    r.pending = vec![vec![0xf8, 0xff, 0xfe]];
    let mut output = Output {
        refusal: Some("BUSY"),
        ..Output::default()
    };
    r.fill_into(&mut output).unwrap();
    assert!(!output.closed);
    assert!(!r.closing);
    r.fill_into(&mut output).unwrap();
    assert_eq!(output.accepted, [vec![0xf8, 0xff, 0xfe]]);
    assert!(output.closed);
}

#[test]
fn a_real_audio_refusal_still_stops_the_recitation() {
    let mut r = recital();
    let mut output = Output {
        refusal: Some("CONFLICT"),
        ..Output::default()
    };
    assert_eq!(r.fill_into(&mut output), Err("CONFLICT".to_owned()));
    assert!(output.accepted.is_empty());
}
