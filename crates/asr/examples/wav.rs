//! Transcribes a 16 kHz WAV file as if it were playing live, and prints each event with
//! the time it would have appeared, in seconds from the start of the audio.
//!
//!     ASR_MODEL='{"nemo_ctc":{"model":"<dir>/model.int8.onnx"},"tokens":"<dir>/tokens.txt","num_threads":4}' \
//!     ASR_VAD=<path>/silero_vad.onnx cargo run --release --example wav -- file.wav [seconds]
//!
//! Audio arrives in 100 ms chunks. Time is a virtual clock that runs no faster than the
//! audio and adds the measured cost of each call, so the run takes only as long as the
//! decodes; chunks that arrived while a call ran are passed together to the next one.

mod common;

use std::time::Instant;

use asr::SAMPLE_RATE;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("usage: wav <file.wav> [seconds]")?;
    let seconds: Option<f64> = args.next().map(|s| s.parse()).transpose()?;

    let mut wav = hound::WavReader::open(path)?;
    let spec = wav.spec();
    if spec.sample_rate as usize != SAMPLE_RATE || spec.channels != 1 {
        return Err(format!("need 16 kHz mono, got {spec:?}").into());
    }
    let mut samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => wav.samples().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => wav
            .samples::<i32>()
            .map(|s| s.map(|s| s as f32 / (1 << (spec.bits_per_sample - 1)) as f32))
            .collect::<Result<_, _>>()?,
    };
    if let Some(seconds) = seconds {
        samples.truncate((seconds * SAMPLE_RATE as f64) as usize);
    }
    // Trailing silence so the last line ends.
    samples.extend(std::iter::repeat_n(0.0, SAMPLE_RATE));

    let mut transcriber = common::transcriber()?;
    let chunk = SAMPLE_RATE / 10;
    let mut clock = 0.0;
    let mut compute = 0.0;
    let mut fed = 0;
    while fed < samples.len() {
        let arrived = (fed + chunk).min(samples.len()) as f64 / SAMPLE_RATE as f64;
        clock = f64::max(clock, arrived);
        let until = ((clock * SAMPLE_RATE as f64) as usize / chunk * chunk)
            .max(fed + chunk)
            .min(samples.len());
        let started = Instant::now();
        let events = transcriber.push(&samples[fed..until]);
        let cost = started.elapsed().as_secs_f64();
        clock += cost;
        compute += cost;
        fed = until;
        for event in &events {
            common::print(clock, event);
        }
    }
    let audio = samples.len() as f64 / SAMPLE_RATE as f64;
    println!(
        "{audio:.1} s of audio, {compute:.1} s of compute ({:.3} per second)",
        compute / audio
    );
    Ok(())
}
