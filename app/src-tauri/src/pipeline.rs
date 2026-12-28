//! System audio in, captions out: capture, speech recognition, analysis, then a `caption`
//! event to the overlay for every change of the line being spoken.

use std::error::Error;
use std::fs::File;
use std::sync::mpsc;
use std::time::Duration;

use asr::{Config, OfflineModelConfig, Transcriber, SAMPLE_RATE};
use capture::Capture;
use serde::Deserialize;
use tauri::{AppHandle, Emitter};
use types::{Analyzer, Caption, Transcript};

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
            if is_final {
                let roman: Vec<&str> = tokens.iter().filter_map(|t| t.roman.as_deref()).collect();
                println!("{text}\n{}\n", roman.join(" "));
            }
            app.emit(
                "caption",
                Caption {
                    lang: pack.lang.clone(),
                    tokens,
                    translation: None,
                    is_final,
                },
            )?;
        }
    }
}
