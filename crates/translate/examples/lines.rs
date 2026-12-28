//! Translates lines from stdin, one at a time, with timings.
//!
//!     cargo run --release --example lines -- config.json < lines.txt
//!
//! `config.json` is a `translate::Config`, the `translation` object of a language pack.

use std::io::BufRead;
use std::time::Instant;

use translate::{Config, Llama};
use types::Translator;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: lines <config.json> < lines.txt")?;
    let config: Config = serde_json::from_reader(std::fs::File::open(path)?)?;

    let start = Instant::now();
    let mut translator = Llama::open(config)?;
    println!("loaded in {:.2} s\n", start.elapsed().as_secs_f64());

    let mut times = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let start = Instant::now();
        let text = translator.translate(&line, &[])?;
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        println!("{line}\n{text}\n{ms:.0} ms\n");
        times.push(ms);
    }
    times.sort_by(f64::total_cmp);
    println!(
        "median {:.0} ms over {} lines",
        times[times.len() / 2],
        times.len()
    );
    Ok(())
}
