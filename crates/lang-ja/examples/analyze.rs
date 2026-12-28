//! Prints the romaji of each line read from stdin, then the time per line on stderr.
//! `cargo run --release --example analyze -- path/to/system.dic < lines.txt`
//! With `-v` after the path, prints every token instead.

use std::io::BufRead;
use std::time::{Duration, Instant};

use types::Analyzer;

fn main() {
    let mut args = std::env::args().skip(1);
    let ja = lang_ja::Japanese::open(args.next().expect("dictionary path")).unwrap();
    let verbose = args.next().as_deref() == Some("-v");
    let mut times: Vec<Duration> = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let start = Instant::now();
        let tokens = ja.analyze(&line);
        times.push(start.elapsed());
        if verbose {
            for t in &tokens {
                println!(
                    "{}\t{}\t{}\t{}",
                    t.surface,
                    t.reading.as_deref().unwrap_or("-"),
                    t.roman.as_deref().unwrap_or("-"),
                    t.lemma.as_deref().unwrap_or("-")
                );
            }
            println!();
        } else {
            let roman: Vec<&str> = tokens.iter().filter_map(|t| t.roman.as_deref()).collect();
            println!("{}", roman.join(" "));
        }
    }
    times.sort();
    eprintln!(
        "lines {}, median {:?}, worst {:?}",
        times.len(),
        times[times.len() / 2],
        times[times.len() - 1]
    );
}
