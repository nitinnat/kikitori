//! System audio in, captions out: capture, speech recognition, analysis, then a `caption`
//! event to every window for each change of the line being spoken. Finished lines are
//! translated on their own thread and sent again with the translation.
//!
//! One pack runs at a time. `start` stops the running one, if any, and loads another.

use std::collections::VecDeque;
use std::error::Error;
use std::fs::File;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use asr::{Config, OfflineModelConfig, Transcriber, SAMPLE_RATE};
use capture::Capture;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use types::{Analyzer, Caption, Transcript, Translator};

/// Finished lines kept for the history window.
const HISTORY: usize = 200;

/// Starting capture blocks until the system-audio prompt is answered, which cannot happen
/// while the screen is locked; an exit waits for the pipeline no longer than this.
const STOP_WAIT: Duration = Duration::from_secs(5);

/// Wait before trying again when capture fails to start.
const CAPTURE_RETRY: Duration = Duration::from_secs(2);

/// A line in progress is translated again each time it has grown by this many characters, so
/// the meaning starts to show before the line ends.
const EARLY_TRANSLATION: usize = 5;

/// After this much audio that is all zeros, the OS is most likely withholding it.
const SILENT: usize = 5 * SAMPLE_RATE;

#[cfg(target_os = "macos")]
const NO_SOUND: &str = "Nothing has been heard yet. If something is playing, allow system audio \
    recording for this app in System Settings > Privacy & Security > Screen & System Audio \
    Recording, then restart it.";
#[cfg(not(target_os = "macos"))]
const NO_SOUND: &str =
    "Nothing has been heard yet. If something is playing, check that this app may record system audio.";

/// Where the running pack comes from.
#[derive(Clone)]
pub enum Source {
    /// A manifest file named on the command line or in `PACK`, for development.
    File(String),
    /// A pack installed by the app.
    Installed(packs::Pack),
}

impl Source {
    pub fn id(&self) -> Option<&str> {
        match self {
            Source::File(_) => None,
            Source::Installed(pack) => Some(&pack.id),
        }
    }
}

/// What the caption window and the tray show about the pipeline.
#[derive(Clone, PartialEq, Serialize)]
#[serde(tag = "state", content = "name", rename_all = "snake_case")]
pub enum Status {
    /// No pack is installed.
    NoPack,
    /// The models of the named pack are loading.
    Loading(String),
    /// Listening, or stopped by a problem.
    Running,
}

/// What the app shell and the pipeline share.
pub struct Control {
    /// Capture runs only while this is set.
    pub listening: AtomicBool,
    /// Recent finished lines, oldest first.
    pub history: Mutex<VecDeque<Caption>>,
    /// Something the user has to fix, in plain words.
    pub problem: Mutex<Option<String>>,
    pub status: Mutex<Status>,
    /// The pack last asked for, which may still be loading.
    pub source: Mutex<Option<Source>>,
    /// Numbers lines across packs, so a page never takes a new pack's line for an old one.
    line: AtomicU64,
    switches: Mutex<mpsc::Sender<Switch>>,
}

/// Run `then` once the running pack has stopped, then start `source`.
type Switch = (Option<Source>, Box<dyn FnOnce() + Send>);

impl Control {
    pub fn new(app: &AppHandle) -> Self {
        let (tx, rx) = mpsc::channel::<Switch>();
        let app = app.clone();
        // Switches run in order on one thread, so the last pack asked for is the one that runs.
        std::thread::spawn(move || {
            let mut running: Option<(Arc<AtomicBool>, JoinHandle<()>)> = None;
            for (source, then) in rx {
                if let Some((stop, thread)) = running.take() {
                    stop.store(true, Ordering::Relaxed);
                    let _ = thread.join();
                }
                then();
                report(&app, None);
                let Some(source) = source else {
                    status(&app, Status::NoPack);
                    continue;
                };
                let stop = Arc::new(AtomicBool::new(false));
                let thread = {
                    let (app, stop) = (app.clone(), stop.clone());
                    std::thread::spawn(move || {
                        if let Err(e) = run(source, &app, &stop) {
                            eprintln!("pipeline: {e}");
                            report(&app, Some(e.to_string()));
                            status(&app, Status::Running);
                        }
                    })
                };
                running = Some((stop, thread));
            }
        });
        Self {
            listening: AtomicBool::new(false),
            history: Mutex::default(),
            problem: Mutex::default(),
            status: Mutex::new(Status::NoPack),
            source: Mutex::default(),
            line: AtomicU64::new(0),
            switches: Mutex::new(tx),
        }
    }
}

/// Stops the running pack and starts `source`, or nothing.
pub fn start(app: &AppHandle, source: Option<Source>) {
    start_after(app, source, || {});
}

/// Like `start`, running `then` while no pack is running.
pub fn start_after(app: &AppHandle, source: Option<Source>, then: impl FnOnce() + Send + 'static) {
    let control = app.state::<Control>();
    *control.source.lock().unwrap() = source.clone();
    let _ = control
        .switches
        .lock()
        .unwrap()
        .send((source, Box::new(then)));
}

/// Stops the running pack and waits until it has, or for `STOP_WAIT`.
pub fn stop(app: &AppHandle) {
    let (tx, rx) = mpsc::channel();
    start_after(app, None, move || {
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(STOP_WAIT);
}

fn status(app: &AppHandle, status: Status) {
    *app.state::<Control>().status.lock().unwrap() = status.clone();
    crate::show_status(app, &status);
    let _ = app.emit("status", status);
}

/// The last finished line as text to paste: the script, its romanization and its translation.
pub fn last_line(app: &AppHandle) -> Option<String> {
    let control = app.state::<Control>();
    let history = control.history.lock().unwrap();
    let caption = history.back()?;
    let join = |parts: Vec<&str>, between: &str| parts.join(between);
    let script = join(
        caption.tokens.iter().map(|t| t.surface.as_str()).collect(),
        if caption.spaced { " " } else { "" },
    );
    let roman = join(
        caption
            .tokens
            .iter()
            .filter_map(|t| t.roman.as_deref())
            .collect(),
        " ",
    );
    let lines = [Some(script), Some(roman), caption.translation.clone()];
    Some(
        lines
            .into_iter()
            .flatten()
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
    )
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

/// A language pack's manifest, with absolute paths.
#[derive(Deserialize)]
pub struct Pack {
    /// BCP 47 tag of the spoken language.
    lang: String,
    /// Whether the script puts spaces between words.
    #[serde(default)]
    spaced: bool,
    /// The speech model, in sherpa-onnx's terms.
    speech_model: OfflineModelConfig,
    vad_model: String,
    /// Names one of the analysers in `analyser`.
    analyser: String,
    /// The analyser's dictionary.
    dictionary: String,
    translation: Option<translate::Config>,
}

/// The analysers built into the app, by the name a pack's manifest gives.
fn analyser(pack: &Pack) -> Result<Box<dyn Analyzer>, Box<dyn Error>> {
    match pack.analyser.as_str() {
        "ja" => Ok(Box::new(lang_ja::Japanese::open(&pack.dictionary)?)),
        name => Err(format!("this version of the app has no analyser called {name}").into()),
    }
}

impl Source {
    /// The pack's name to show and its manifest.
    fn open(&self, app: &AppHandle) -> Result<(String, Pack), Box<dyn Error>> {
        match self {
            Source::File(path) => {
                let read = || -> Result<Pack, Box<dyn Error>> {
                    Ok(serde_json::from_reader(File::open(path)?)?)
                };
                let pack =
                    read().map_err(|e| format!("Could not read the language pack {path}: {e}"))?;
                Ok((pack.lang.clone(), pack))
            }
            Source::Installed(pack) => {
                let read = || -> Result<Pack, Box<dyn Error>> {
                    let dir = crate::languages::dir(app)?;
                    Ok(serde_json::from_value(packs::load(&pack.id, &dir)?)?)
                };
                let manifest = read()
                    .map_err(|e| format!("Could not read the {} language pack: {e}", pack.name))?;
                Ok((pack.name.clone(), manifest))
            }
        }
    }
}

/// Stops the translation thread with the pipeline, so that the next pack can load its
/// model: llama.cpp allows one per process.
struct Translations {
    tx: Option<mpsc::Sender<(String, Caption, Instant)>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Translations {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Runs `source` until `stop` is set.
fn run(source: Source, app: &AppHandle, stop: &AtomicBool) -> Result<(), Box<dyn Error>> {
    let (name, pack) = source.open(app)?;
    status(app, Status::Loading(name));
    let analyzer =
        analyser(&pack).map_err(|e| format!("Could not load the language analyser: {e}"))?;
    let mut speech_model = pack.speech_model;
    // Each pass over a line costs about a third less with 8 threads than with 4; two cores
    // are left for the player and the rest of the app.
    speech_model.num_threads =
        std::thread::available_parallelism().map_or(4, |n| (n.get() as i32 - 2).clamp(2, 8));
    let mut transcriber = Transcriber::new(Config {
        model: speech_model,
        vad_model: pack.vad_model,
    })
    .map_err(|e| format!("Could not load the speech model: {e}"))?;

    let mut translations = Translations {
        tx: None,
        thread: None,
    };
    if let Some(config) = pack.translation {
        let (tx, rx) = mpsc::channel();
        let app = app.clone();
        translations.tx = Some(tx);
        translations.thread = Some(std::thread::spawn(move || {
            if let Err(e) = translate(config, rx, &app) {
                report(&app, Some(format!("Translation stopped: {e}")));
            }
        }));
    }
    status(app, Status::Running);

    let control = app.state::<Control>();
    let (tx, rx) = mpsc::channel();
    let mut capture = None;
    // A player that is paused or muted also sends zeros, so the warning is only for a
    // version of the app that has never heard anything: the file names the last one that has.
    let version = app.package_info().version.to_string();
    let heard = app.path().app_config_dir()?.join("heard");
    let mut works = std::fs::read_to_string(&heard).is_ok_and(|v| v == version);
    // Zeros received since capture started, until the first sound.
    let mut zeros = Some(0);
    // Characters of the line in progress when its translation was last asked for.
    let mut translated = 0;
    let mut playing = None;
    while !stop.load(Ordering::Relaxed) {
        if control.listening.load(Ordering::Relaxed) != capture.is_some() {
            capture = match capture {
                Some(_) => None,
                None => {
                    let tx = tx.clone();
                    zeros = Some(0);
                    match Capture::start(move |chunk: &[f32]| {
                        let _ = tx.send(chunk.to_vec());
                    }) {
                        Ok(capture) => {
                            report(app, None);
                            Some(capture)
                        }
                        // Seen right after the app is replaced by an update; it passes.
                        Err(e) => {
                            report(app, Some(format!("Could not capture system audio: {e}")));
                            std::thread::sleep(CAPTURE_RETRY);
                            None
                        }
                    }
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
        // A paused player sends nothing or zeros; the page keeps the last line up meanwhile.
        let sound = samples.iter().any(|&s| s != 0.0);
        if playing != Some(sound) {
            playing = Some(sound);
            app.emit("sound", sound)?;
        }
        if let Some(n) = zeros {
            if sound {
                zeros = None;
                report(app, None);
                if !works {
                    works = true;
                    let _ = std::fs::write(&heard, &version);
                }
            } else if works {
                zeros = None;
            } else if n + samples.len() > SILENT {
                report(app, Some(NO_SOUND.into()));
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
            let line = control.line.load(Ordering::Relaxed);
            let caption = Caption {
                lang: pack.lang.clone(),
                spaced: pack.spaced,
                line,
                tokens,
                translation: None,
                is_final,
            };
            app.emit("caption", &caption)?;
            let length = text.chars().count();
            if !is_final && length >= translated + EARLY_TRANSLATION {
                translated = length;
                if let Some(tx) = &translations.tx {
                    let _ = tx.send((text.clone(), caption.clone(), Instant::now()));
                }
            }
            if is_final {
                translated = 0;
            }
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
                if let Some(tx) = &translations.tx {
                    let _ = tx.send((text, caption, Instant::now()));
                }
                control.line.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    Ok(())
}

/// Translates finished lines as they come, skipping any that a newer one has overtaken.
fn translate(
    config: translate::Config,
    rx: mpsc::Receiver<(String, Caption, Instant)>,
    app: &AppHandle,
) -> Result<(), Box<dyn Error>> {
    let mut translator = translate::Llama::open(config)
        .map_err(|e| format!("Could not load the translation model: {e}"))?;
    let mut waiting = VecDeque::new();
    loop {
        if waiting.is_empty() {
            let Ok(next) = rx.recv() else { break };
            waiting.push_back(next);
        }
        waiting.extend(rx.try_iter());
        // The newest finished line goes first and takes everything before it with it;
        // without one, only the newest state of the line in progress is worth translating.
        let skip = waiting
            .iter()
            .rposition(|(_, caption, _)| caption.is_final)
            .unwrap_or(waiting.len() - 1);
        let (text, mut caption, finished) = waiting.drain(..=skip).next_back().unwrap();
        let translation = translator.translate(&text, &[])?;
        if !caption.is_final {
            app.emit("provisional", (caption.line, translation))?;
            continue;
        }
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
