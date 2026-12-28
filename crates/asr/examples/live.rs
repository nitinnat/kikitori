//! Transcribes system audio and prints each event with seconds since start.
//!
//!     ASR_MODEL=... ASR_VAD=... cargo run --release --example live -- [seconds]
//!
//! See `wav.rs` for the two variables.

mod common;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use asr::SAMPLE_RATE;
use capture::Capture;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let seconds: u64 = std::env::args().nth(1).map_or(Ok(60), |s| s.parse())?;
    let mut transcriber = common::transcriber()?;

    let (tx, rx) = mpsc::channel();
    let capture = Capture::start(move |chunk| {
        let _ = tx.send(chunk.to_vec());
    })?;
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(seconds) {
        let mut samples = rx
            .recv_timeout(Duration::from_millis(100))
            // macOS sends nothing while nothing plays; silence lets a cut-off line end.
            .unwrap_or_else(|_| vec![0.0; SAMPLE_RATE / 10]);
        // Everything that arrived during the last decode goes in at once.
        samples.extend(rx.try_iter().flatten());
        for event in transcriber.push(&samples) {
            common::print(started.elapsed().as_secs_f64(), &event);
        }
    }
    capture.stop();
    Ok(())
}
