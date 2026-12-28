//! Speech recognition: 16 kHz mono audio in, lines of text out.
//!
//! A voice detector finds where each line starts and ends. While a line is in progress
//! the offline model decodes the whole line so far every 0.15 s of new audio, and only
//! the prefix two consecutive decodes agree on is shown, once it is no shorter than the
//! text already shown. When the line ends, one last decode gives the final text.

use sherpa_onnx::{
    OfflineRecognizer, OfflineRecognizerConfig, SileroVadModelConfig, VadModelConfig,
    VoiceActivityDetector,
};
use types::Transcript;

pub use sherpa_onnx::OfflineModelConfig;

pub const SAMPLE_RATE: usize = 16_000;

/// Samples per voice-detector step; the only size Silero accepts at 16 kHz.
const WINDOW: usize = 512;
const MIN_SPEECH: f32 = 0.1;
const END_SILENCE: f32 = 0.15;
const PARTIAL_EVERY: usize = SAMPLE_RATE * 15 / 100;
/// Past this the detector itself ends a line at a shorter pause than usual.
const SOFT_MAX_LINE: f32 = 3.0;
/// The detector does not always notice such a pause, so past the same length a line is
/// also cut at its longest gap between tokens, if that gap is at least `MIN_GAP`.
const MIN_GAP: f32 = 0.48;
/// Tokens this close to the end of the audio may still change, so no cut is made there.
const UNSETTLED: f32 = 0.6;
/// Past this a line is split even if nobody stops talking, so decodes stay cheap.
const MAX_LINE: usize = 15 * SAMPLE_RATE;
/// Audio kept from before the window in which the detector reports speech. It reports
/// late by more than `MIN_SPEECH`: with less than this the first syllable of a line is lost.
const LOOKBACK: usize = WINDOW + SAMPLE_RATE / 4;

pub struct Config {
    /// The offline model and its files, in sherpa-onnx's terms, so a language pack can
    /// name any model sherpa-onnx can load.
    pub model: OfflineModelConfig,
    /// Path to `silero_vad.onnx`.
    pub vad_model: String,
}

#[derive(Debug)]
pub struct Error(String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub struct Transcriber {
    recognizer: OfflineRecognizer,
    vad: VoiceActivityDetector,
    lines: Lines,
}

impl Transcriber {
    pub fn new(config: Config) -> Result<Self, Error> {
        let recognizer = OfflineRecognizer::create(&OfflineRecognizerConfig {
            model_config: config.model,
            ..Default::default()
        })
        .ok_or_else(|| Error("could not load the speech model".into()))?;
        let vad = VoiceActivityDetector::create(
            &VadModelConfig {
                silero_vad: SileroVadModelConfig {
                    model: Some(config.vad_model),
                    threshold: 0.5,
                    min_silence_duration: END_SILENCE,
                    min_speech_duration: MIN_SPEECH,
                    window_size: WINDOW as i32,
                    max_speech_duration: SOFT_MAX_LINE,
                },
                sample_rate: SAMPLE_RATE as i32,
                num_threads: 1,
                ..Default::default()
            },
            30.0,
        )
        .ok_or_else(|| Error("could not load the voice detector".into()))?;
        Ok(Self {
            recognizer,
            vad,
            lines: Lines::default(),
        })
    }

    /// Feeds audio of any length and returns what changed. Decodes run inside this call,
    /// at most one partial per call, so a caller that passes everything that arrived
    /// while the last call ran never falls behind: due partials are skipped, not queued.
    pub fn push(&mut self, samples: &[f32]) -> Vec<Transcript> {
        let Self {
            recognizer,
            vad,
            lines,
        } = self;
        lines.push(
            samples,
            |window| {
                vad.accept_waveform(window);
                // Lines are cut from our own copy of the audio, so its segments are unused.
                vad.clear();
                vad.detected()
            },
            || {
                vad.flush();
                vad.clear();
            },
            |audio| {
                let stream = recognizer.create_stream();
                stream.accept_waveform(SAMPLE_RATE as i32, audio);
                recognizer.decode(&stream);
                stream
                    .get_result()
                    .map(|r| Decoded {
                        text: r.text,
                        tokens: r
                            .tokens
                            .into_iter()
                            .zip(r.timestamps.unwrap_or_default())
                            .collect(),
                    })
                    .unwrap_or_default()
            },
        )
    }
}

#[derive(Default)]
struct Decoded {
    text: String,
    /// Each token with the time it starts, in seconds from the start of the audio.
    tokens: Vec<(String, f32)>,
}

impl Decoded {
    /// The longest gap between tokens that is settled and at least `MIN_GAP`: the text
    /// before it, and the sample at which the rest of the line starts.
    ///
    /// The first token is timed at the start of the audio however late its word is spoken,
    /// so the gap after it is no pause: a cut there ends the line after its first word and
    /// starts the rest inside that word, which decodes as the word again.
    fn cut(&self, samples: usize) -> Option<(String, usize)> {
        let settled = samples as f32 / SAMPLE_RATE as f32 - UNSETTLED;
        let (i, gap) = self
            .tokens
            .windows(2)
            .enumerate()
            .skip(1)
            .filter(|(_, pair)| pair[1].1 <= settled)
            .map(|(i, pair)| (i, pair[1].1 - pair[0].1))
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        if gap < MIN_GAP {
            return None;
        }
        let before: String = self.tokens[..=i].iter().map(|(t, _)| t.as_str()).collect();
        let start = ((self.tokens[i].1 + gap / 2.0) * SAMPLE_RATE as f32) as usize;
        // Sentence-piece tokens mark the start of a word with U+2581.
        Some((before.replace('\u{2581}', " ").trim().to_string(), start))
    }
}

/// Line segmentation and partial-text agreement, apart from the models.
#[derive(Default)]
struct Lines {
    /// The line so far, or the last `LOOKBACK` samples while nobody is speaking.
    audio: Vec<f32>,
    /// Samples short of a whole detector window.
    unfed: Vec<f32>,
    speaking: bool,
    /// Length of `audio` at the last partial decode.
    decoded: usize,
    previous: String,
    shown: String,
}

impl Lines {
    fn push(
        &mut self,
        samples: &[f32],
        mut is_speech: impl FnMut(&[f32]) -> bool,
        mut split: impl FnMut(),
        mut decode: impl FnMut(&[f32]) -> Decoded,
    ) -> Vec<Transcript> {
        let mut events = Vec::new();
        let mut unfed = std::mem::take(&mut self.unfed);
        unfed.extend_from_slice(samples);
        let windows = unfed.chunks_exact(WINDOW);
        self.unfed = windows.remainder().to_vec();
        for window in windows {
            self.audio.extend_from_slice(window);
            let speech = is_speech(window);
            if self.speaking && !speech {
                events.extend(self.finish(decode(&self.audio).text));
                // The lookback must not reach back into the line that just ended.
                self.audio.clear();
            } else if self.speaking && self.audio.len() >= MAX_LINE {
                split();
                events.extend(self.finish(decode(&self.audio).text));
                self.audio.clear();
            }
            if !speech {
                self.audio
                    .drain(..self.audio.len().saturating_sub(LOOKBACK));
            }
            self.speaking = speech;
        }

        if self.speaking && self.audio.len() >= self.decoded + PARTIAL_EVERY {
            self.decoded = self.audio.len();
            let decoded = decode(&self.audio);
            if self.audio.len() >= (SOFT_MAX_LINE * SAMPLE_RATE as f32) as usize
                && let Some((before, start)) = decoded.cut(self.audio.len())
            {
                events.extend(self.finish(before));
                self.audio.drain(..start);
                return events;
            }
            let text = decoded.text;
            let agreed: String = self
                .previous
                .chars()
                .zip(text.chars())
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| a)
                .collect();
            // Text that shrinks on screen is distracting, so a shorter agreement waits.
            if agreed != self.shown && agreed.chars().count() >= self.shown.chars().count() {
                events.push(Transcript::Partial(agreed.clone()));
                self.shown = agreed;
            }
            self.previous = text;
        }
        events
    }

    fn finish(&mut self, text: String) -> Option<Transcript> {
        let shown = std::mem::take(&mut self.shown);
        self.previous.clear();
        self.decoded = 0;
        (!text.is_empty() || !shown.is_empty()).then_some(Transcript::Final(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: usize = SAMPLE_RATE;

    /// Feeds `total` samples in chunks of `chunk`, each sample holding its own index, with
    /// the detector reporting speech over `speech` (a sample range, already including the
    /// detector's trailing silence). Returns the events and the audio of every decode.
    fn run(
        total: usize,
        chunk: usize,
        speech: std::ops::Range<usize>,
        mut text: impl FnMut(usize) -> String,
    ) -> (Vec<Transcript>, Vec<Vec<f32>>, usize) {
        let audio: Vec<f32> = (0..total).map(|i| i as f32).collect();
        let mut lines = Lines::default();
        let (mut events, mut decodes, mut splits, mut fed) = (Vec::new(), Vec::new(), 0, 0);
        for piece in audio.chunks(chunk) {
            events.extend(lines.push(
                piece,
                |_| {
                    fed += WINDOW;
                    speech.contains(&(fed - 1))
                },
                || splits += 1,
                |a| {
                    decodes.push(a.to_vec());
                    Decoded {
                        text: text(decodes.len()),
                        tokens: Vec::new(),
                    }
                },
            ));
        }
        (events, decodes, splits)
    }

    #[test]
    fn cuts_a_long_line_at_its_longest_settled_gap() {
        let tokens = |times: &[f32]| Decoded {
            text: String::new(),
            tokens: times.iter().map(|&t| ("あ".to_string(), t)).collect(),
        };
        // Gaps of 0.2, 0.6 and 0.2 s; the audio is 3 s long, so all are settled.
        let (before, start) = tokens(&[0.5, 0.7, 1.3, 1.5]).cut(3 * S).unwrap();
        assert_eq!(before, "ああ");
        assert_eq!(start, S);
        // No gap is long enough.
        assert!(tokens(&[0.5, 0.7, 0.9]).cut(3 * S).is_none());
        // The long gap ends too close to the end of the audio to trust.
        assert!(tokens(&[0.5, 0.7, 2.6]).cut(3 * S).is_none());
        // The only long gap follows the first token.
        assert!(tokens(&[0.0, 0.6, 0.8, 1.0]).cut(3 * S).is_none());
    }

    #[test]
    fn shows_only_what_two_decodes_agree_on_and_never_less() {
        let texts = [
            "あい",
            "あいう",
            "あいうえ",
            "あかさ",
            "あかさた",
            "あかさたな",
        ];
        let (events, decodes, _) = run(4 * S, S / 10, S..3 * S, |n| {
            texts.get(n - 1).map_or("あかさたなは", |t| t).to_string()
        });
        assert!(decodes.len() > texts.len());
        assert_eq!(
            events[..4],
            [
                Transcript::Partial("あい".into()),
                Transcript::Partial("あいう".into()),
                Transcript::Partial("あかさ".into()),
                Transcript::Partial("あかさた".into()),
            ]
        );
        assert_eq!(
            events.last(),
            Some(&Transcript::Final("あかさたなは".into()))
        );
    }

    #[test]
    fn a_line_runs_from_speech_start_until_the_detector_ends_it() {
        let (start, end) = (S, 3 * S);
        let end_silence = (END_SILENCE * S as f32) as usize;
        let detected_from = start + (MIN_SPEECH * S as f32) as usize;
        let detected = detected_from..end + end_silence;
        let (events, decodes, splits) = run(5 * S, 333, detected, |_| "x".into());
        assert_eq!(splits, 0);
        assert_eq!(events.last(), Some(&Transcript::Final("x".into())));
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Transcript::Final(_)))
                .count(),
            1
        );
        // The detector sees whole windows, so boundaries are a window or two off.
        let line = decodes.last().unwrap();
        let first = line[0] as usize;
        let kept = detected_from + WINDOW - LOOKBACK;
        assert!(first.abs_diff(kept) <= 2 * WINDOW, "{first}");
        let last = line[line.len() - 1] as usize;
        assert!(last.abs_diff(end + end_silence) <= 2 * WINDOW, "{last}");
    }

    #[test]
    fn decodes_every_partial_interval_and_skips_when_fed_late() {
        let speech = S..4 * S;
        let (_, paced, _) = run(5 * S, S / 10, speech.clone(), |_| "x".into());
        // 3 s of speech in 0.1 s chunks is re-decoded on every second chunk, plus the final.
        assert!((15..=17).contains(&paced.len()), "{}", paced.len());
        let (_, late, _) = run(5 * S, S, speech, |_| "x".into());
        assert!(late.len() <= 5, "{}", late.len());
    }

    #[test]
    fn splits_long_lines_without_losing_audio() {
        let (events, decodes, splits) = run(42 * S, S / 10, S..41 * S, |_| "x".into());
        assert_eq!(splits, 2);
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Transcript::Final(_)))
                .count(),
            3
        );
        assert!(decodes.iter().all(|d| d.len() < MAX_LINE + WINDOW));
        // Each line starts where the previous line's final decode ended.
        for pair in decodes.windows(2) {
            if pair[0][0] != pair[1][0] {
                assert_eq!(pair[1][0], pair[0][pair[0].len() - 1] + 1.0);
            }
        }
    }

    #[test]
    fn silence_alone_decodes_nothing() {
        let (events, decodes, _) = run(10 * S, 1000, 0..0, |_| "x".into());
        assert!(events.is_empty() && decodes.is_empty());
    }
}
