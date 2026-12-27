//! Captures system audio and prints its level four times a second.
//!
//!     cargo run --example levels -- [seconds] [out.wav]

use std::sync::mpsc;
use std::time::{Duration, Instant};

use capture::{Capture, SAMPLE_RATE};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let seconds: u64 = args.next().map_or(Ok(10), |s| s.parse())?;
    let wav_path = args.next();

    let (tx, rx) = mpsc::channel();
    let started = Instant::now();
    let capture = Capture::start(move |chunk| {
        let _ = tx.send((Instant::now(), chunk.to_vec()));
    })?;
    println!(
        "started in {:.0} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );

    let window = SAMPLE_RATE as usize / 4;
    let end = Instant::now() + Duration::from_secs(seconds);
    let mut samples: Vec<f32> = Vec::new();
    let mut printed = 0;
    let mut arrivals = Vec::new();
    while let Ok((at, chunk)) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
        arrivals.push((at, chunk.len()));
        samples.extend(chunk);
        while samples.len() - printed >= window {
            let w = &samples[printed..printed + window];
            let rms = (w.iter().map(|s| s * s).sum::<f32>() / window as f32).sqrt();
            let peak = w.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            println!(
                "{:6.2} s  rms {:6.1} dBFS  peak {:.4}",
                printed as f32 / SAMPLE_RATE as f32,
                20.0 * rms.log10(),
                peak
            );
            printed += window;
        }
    }
    capture.stop();

    let mut gaps: Vec<f64> = arrivals
        .windows(2)
        .map(|w| (w[1].0 - w[0].0).as_secs_f64() * 1000.0)
        .collect();
    gaps.sort_by(f64::total_cmp);
    if arrivals.is_empty() {
        println!("No audio arrived. macOS delivers nothing while no app is playing sound.");
    } else {
        let per_chunk = samples.len() as f64 / arrivals.len() as f64;
        println!(
            "{} chunks of {per_chunk:.0} samples ({:.1} ms) on average; gap between chunks \
             {:.1} ms median, {:.1} ms longest",
            arrivals.len(),
            per_chunk * 1000.0 / SAMPLE_RATE as f64,
            gaps.get(gaps.len() / 2).unwrap_or(&0.0),
            gaps.last().unwrap_or(&0.0),
        );
        if samples.iter().all(|&s| s == 0.0) {
            println!(
                "Every sample was zero. If something was audibly playing, the app that \
                 launched this binary lacks permission: System Settings > Privacy & Security > \
                 Screen & System Audio Recording > System Audio Recording Only."
            );
        }
    }

    if let Some(path) = wav_path {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: SAMPLE_RATE,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut wav = hound::WavWriter::create(&path, spec)?;
        for &s in &samples {
            wav.write_sample(s)?;
        }
        wav.finalize()?;
        println!("wrote {path}");
    }
    Ok(())
}
