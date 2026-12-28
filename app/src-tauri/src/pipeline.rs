//! System audio in, captions out: capture, speech recognition, analysis, then a `caption`
//! event to the overlay for every change of the line being spoken. Finished lines are
//! translated on their own thread and sent again with the translation.

use std::error::Error;
use std::fs::File;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use asr::{Config, OfflineModelConfig, Transcriber, SAMPLE_RATE};
use capture::Capture;
use serde::Deserialize;
use tauri::{AppHandle, Emitter};
use types::{Analyzer, Caption, Transcript, Translator};

/// A language pack's manifest. Paths are absolute until packs are installed by the app.
#[derive(Deserialize)]
pub struct Pack {
    /// BCP 47 tag of the spoken language.
    lang: String,
    /// The speech model, in sherpa-onnx's terms.
    speech_model: OfflineModelConfig,
    vad_model: String,
    /// The analyser's dictionary.
    dictionary: String,
    translation: Option<translate::Config>,
}

impl Pack {
    pub fn open(path: &str) -> Result<Self, Box<dyn Error>> {
        Ok(serde_json::from_reader(File::open(path)?)?)
    }

    fn analyzer(&self) -> Result<Box<dyn Analyzer>, Box<dyn Error>> {
        match self.lang.as_str() {
            "ja" => Ok(Box::new(lang_ja::Japanese::open(&self.dictionary)?)),
            lang => Err(format!("no analyser for {lang}").into()),
        }
    }
}

pub fn run(pack: Pack, app: AppHandle) -> Result<(), Box<dyn Error>> {
    let analyzer = pack.analyzer()?;
    let mut transcriber = Transcriber::new(Config {
        model: pack.speech_model,
        vad_model: pack.vad_model,
    })?;

    let translations = pack.translation.map(|config| {
        let (tx, rx) = mpsc::channel();
        let app = app.clone();
        std::thread::spawn(move || {
            if let Err(e) = translate(config, rx, app) {
                eprintln!("translation: {e}");
            }
        });
        tx
    });

    let mut line = 0;
    let (tx, rx) = mpsc::channel();
    let _capture = Capture::start(move |chunk| {
        let _ = tx.send(chunk.to_vec());
    })?;
    loop {
        let mut samples = rx
            .recv_timeout(Duration::from_millis(100))
            // macOS sends nothing while nothing plays; silence lets a cut-off line end.
            .unwrap_or_else(|_| vec![0.0; SAMPLE_RATE / 10]);
        // Everything that arrived during the last decode goes in at once.
        samples.extend(rx.try_iter().flatten());
        for event in transcriber.push(&samples) {
            let (text, is_final) = match event {
                Transcript::Partial(text) => (text, false),
                Transcript::Final(text) => (text, true),
            };
            let tokens = analyzer.analyze(&text);
            let caption = Caption {
                lang: pack.lang.clone(),
                line,
                tokens,
                translation: None,
                is_final,
            };
            app.emit("caption", &caption)?;
            // An empty final only clears a partial that came to nothing.
            if is_final && !text.is_empty() {
                let roman: Vec<&str> = caption
                    .tokens
                    .iter()
                    .filter_map(|t| t.roman.as_deref())
                    .collect();
                println!("{line} {text}\n{line} {}\n", roman.join(" "));
                if let Some(tx) = &translations {
                    let _ = tx.send((text, caption, Instant::now()));
                }
                line += 1;
            }
        }
    }
}

/// Translates finished lines as they come, skipping any that a newer one has overtaken.
fn translate(
    config: translate::Config,
    rx: mpsc::Receiver<(String, Caption, Instant)>,
    app: AppHandle,
) -> Result<(), Box<dyn Error>> {
    let mut translator = translate::Llama::open(config)?;
    while let Ok(mut next) = rx.recv() {
        next = rx.try_iter().last().unwrap_or(next);
        let (text, mut caption, finished) = next;
        let translation = translator.translate(&text, &[])?;
        println!(
            "{} {translation} (+{:.2} s)\n",
            caption.line,
            finished.elapsed().as_secs_f64()
        );
        caption.translation = Some(translation);
        app.emit("caption", caption)?;
    }
    Ok(())
}
