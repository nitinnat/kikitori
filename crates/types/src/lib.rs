//! Types shared by every stage of the pipeline. Nothing here knows which language is running.

use serde::{Deserialize, Serialize};

/// One word of a line as the overlay draws it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Token {
    /// The text as written in the original script.
    pub surface: String,
    /// How to read it, in the language's own phonetic script, when that differs from
    /// `surface` (kana above kanji, pinyin above hanzi).
    pub reading: Option<String>,
    /// The romanization. `None` for tokens with no sound, such as punctuation.
    pub roman: Option<String>,
    /// The dictionary form, for lookups.
    pub lemma: Option<String>,
}

/// Text from the speech recognizer for the line being spoken.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Transcript {
    /// The line so far. Each one replaces the one before and is never shorter than it. The
    /// final text may differ from all of them.
    Partial(String),
    /// The finished line.
    Final(String),
}

/// What the overlay shows for one line.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Caption {
    /// BCP 47 tag of the spoken language.
    pub lang: String,
    /// Whether the language's script puts spaces between words, so tokens are shown with
    /// spaces between them.
    pub spaced: bool,
    /// Counts lines from 0. A line's partial captions, its final one and the final one sent
    /// again with its translation share it.
    pub line: u64,
    pub tokens: Vec<Token>,
    /// Arrives after the line is final, in a second caption for the same line.
    pub translation: Option<String>,
    pub is_final: bool,
}

/// Turns a line of text into tokens. One implementation per language pack.
pub trait Analyzer: Send {
    fn analyze(&self, line: &str) -> Vec<Token>;
}

/// Translates a finished line. `context` holds the lines before it, oldest first.
pub trait Translator: Send {
    fn translate(
        &mut self,
        line: &str,
        context: &[String],
    ) -> Result<String, Box<dyn std::error::Error>>;
}
