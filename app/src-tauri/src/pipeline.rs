//! System audio in, captions out: capture, speech recognition, analysis, then a `caption`
//! event to every window for each change of the line being spoken. Finished lines are
//! translated on their own thread and sent again with the translation.

use std::collections::VecDeque;
use std::error::Error;
use std::fs::File;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

use asr::{Config, OfflineModelConfig, Transcriber, SAMPLE_RATE};
use capture::Capture;
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};
use types::{Analyzer, Caption, Transcript, Translator};

/// Finished lines kept for the history window.
const HISTORY: usize = 200;

/// After this much audio that is all zeros, the OS is most likely withholding it.
const SILENT: usize = 5 * SAMPLE_RATE;

#[cfg(target_os = "macos")]
const NO_SOUND: &str = "No sound is coming through. Allow system audio recording for this app \
    in System Settings > Privacy & Security > Screen & System Audio Recording, then restart it.";
#[cfg(not(target_os = "macos"))]
const NO_SOUND: &str = "No sound is coming through. Check that this app may record system audio.";

/// What the app shell and the pipeline share.
#[derive(Default)]
pub struct Control {
    /// Capture runs only while this is set.
    pub listening: AtomicBool,
    /// Recent finished lines, oldest first.
    pub history: Mutex<VecDeque<Caption>>,
    /// Something the user has to fix, in plain words.
    pub problem: Mutex<Option<String>>,
}

/// Shows `problem` in every window, or clears it.
pub fn report(app: &AppHandle, problem: Option<String>) {
    let control = app.state::<Control>();
    let mut current = control.problem.lock().unwrap();
    if *current != problem {
        *current = problem.clone();
        let _ = app.emit("problem", problem);
    }
}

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
        let read = || -> Result<Self, Box<dyn Error>> {
            Ok(serde_json::from_reader(File::open(path)?)?)
        };
        read().map_err(|e| format!("Could not read the language pack {path}: {e}").into())
    }

    fn analyzer(&self) -> Result<Box<dyn Analyzer>, Box<dyn Error>> {
        match self.lang.as_str() {
            "ja" => Ok(Box::new(lang_ja::Japanese::open(&self.dictionary)?)),
            lang => Err(format!("no analyser for {lang}").into()),
        }
    }
}

pub fn run(pack: Option<String>, app: AppHandle) -> Result<(), Box<dyn Error>> {
    let pack = Pack::open(&pack.ok_or(
        "No language pack. Start the app with the path to a pack manifest, or set PACK to it.",
    )?)?;
    let analyzer = pack
        .analyzer()
        .map_err(|e| format!("Could not load the language analyser: {e}"))?;
    let mut transcriber = Transcriber::new(Config {
        model: pack.speech_model,
        vad_model: pack.vad_model,
    })
    .map_err(|e| format!("Could not load the speech model: {e}"))?;

    let translations = pack.translation.map(|config| {
        let (tx, rx) = mpsc::channel();
        let app = app.clone();
        std::thread::spawn(move || {
            if let Err(e) = translate(config, rx, &app) {
                report(&app, Some(format!("Translation stopped: {e}")));
            }
        });
        tx
    });

    let control = app.state::<Control>();
    let mut line = 0;
    let (tx, rx) = mpsc::channel();
    let mut capture = None;
    // Zeros received since capture started, until the first sound.
    let mut zeros = Some(0);
    loop {
        if control.listening.load(Ordering::Relaxed) != capture.is_some() {
            capture = match capture {
                Some(_) => None,
                None => {
                    let tx = tx.clone();
                    zeros = Some(0);
                    Some(
                        Capture::start(move |chunk: &[f32]| {
                            let _ = tx.send(chunk.to_vec());
                        })
                        .map_err(|e| format!("Could not capture system audio: {e}"))?,
                    )
                }
            };
        }
        // Everything that arrived during the last decode goes in at once.
        let mut samples: Vec<f32> = rx
            .recv_timeout(Duration::from_millis(100))
            .into_iter()
            .chain(rx.try_iter())
            .flatten()
            .collect();
        if let Some(n) = zeros {
            if samples.iter().any(|&s| s != 0.0) {
                zeros = None;
                report(&app, None);
            } else if n + samples.len() > SILENT {
                report(&app, Some(NO_SOUND.into()));
            } else {
                zeros = Some(n + samples.len());
            }
        }
        if samples.is_empty() {
            // macOS sends nothing while nothing plays; silence lets a cut-off line end.
            samples = vec![0.0; SAMPLE_RATE / 10];
        }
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
                let mut history = control.history.lock().unwrap();
                if history.len() == HISTORY {
                    history.pop_front();
                }
                history.push_back(caption.clone());
                drop(history);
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
    app: &AppHandle,
) -> Result<(), Box<dyn Error>> {
    let mut translator = translate::Llama::open(config)
        .map_err(|e| format!("Could not load the translation model: {e}"))?;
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
        let control = app.state::<Control>();
        let mut history = control.history.lock().unwrap();
        if let Some(entry) = history.iter_mut().find(|c| c.line == caption.line) {
            entry.translation = caption.translation.clone();
        }
        drop(history);
        app.emit("caption", caption)?;
    }
    Ok(())
}
