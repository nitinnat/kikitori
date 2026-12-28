//! Japanese analyser: splits a line into the words a learner reads as one, with a hiragana
//! reading over words that contain kanji, modified Hepburn romaji and the dictionary form.
//!
//! Morphemes come from vibrato with UniDic (cwj 3.1.1, the build in vibrato's releases),
//! loaded from a path at run time.

mod number;
mod roman;

use std::{fs::File, io, io::BufReader, path::Path};

use types::Token;
use vibrato::{Dictionary, Tokenizer};

/// Words UniDic reads in a form that is rarer in speech than the one here: kana, pronunciation.
const READINGS: &[(&str, &str, &str)] = &[
    ("私", "ワタシ", "ワタシ"),
    ("お母さん", "オカアサン", "オカーサン"),
    ("お父さん", "オトウサン", "オトーサン"),
    ("お兄さん", "オニイサン", "オニーサン"),
];

pub struct Japanese(Tokenizer);

impl Japanese {
    /// Loads an uncompressed vibrato `system.dic` built from UniDic.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let dict = Dictionary::read(BufReader::new(File::open(path)?)).map_err(io::Error::other)?;
        Ok(Self(Tokenizer::new(dict)))
    }
}

impl types::Analyzer for Japanese {
    fn analyze(&self, line: &str) -> Vec<Token> {
        let mut worker = self.0.new_worker();
        worker.reset_sentence(long_marks(line));
        worker.tokenize();
        let mut morphemes: Vec<Morpheme> = Vec::new();
        for t in worker.token_iter() {
            morphemes.push(Morpheme::new(t.surface(), t.feature(), morphemes.last()));
        }
        let mut tokens: Vec<Token> = group(morphemes).iter().map(Group::token).collect();

        // Show the line as written, with its wave dashes.
        let mut at = 0;
        for token in &mut tokens {
            let end = at + token.surface.len();
            token.surface = line[at..end].to_string();
            at = end;
        }

        // A word ending in っ doubles the consonant that starts the next word.
        for i in 0..tokens.len() {
            let next = tokens
                .get(i + 1)
                .and_then(|t| t.roman.as_deref())
                .and_then(roman::geminate);
            if let Some(roman) = &mut tokens[i].roman
                && roman.ends_with('ッ')
            {
                roman.pop();
                roman.extend(next);
            }
        }
        tokens
    }
}

/// One dictionary entry. Unknown words have only the part of speech.
struct Morpheme {
    surface: String,
    pos: [String; 3],
    /// Conjugated form, such as 連用形-一般.
    form: String,
    base: Option<String>,
    kana: Option<String>,
    pron: Option<String>,
}

impl Morpheme {
    /// `feature` is UniDic's CSV row: pos1-4, cType, cForm, lForm, lemma, orth, pron,
    /// orthBase, ..., iForm (14th from zero), ..., kana (20th), ...
    ///
    /// `prev` corrects two choices UniDic makes without regard to what comes before: the
    /// voiced compound form of a word (川 as がわ) with nothing to compound with, and a
    /// particle は (read わ) at the start of a phrase, where it is the interjection はっ.
    fn new(surface: &str, feature: &str, prev: Option<&Morpheme>) -> Self {
        let mut fields = Vec::new();
        let (mut start, mut quoted) = (0, false);
        for (i, c) in feature.char_indices() {
            match c {
                '"' => quoted = !quoted,
                ',' if !quoted => {
                    fields.push(&feature[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
        }
        fields.push(&feature[start..]);
        let field = |i: usize| fields.get(i).filter(|f| **f != "*").map(|f| f.to_string());
        let pos = [0, 1, 2].map(|i| field(i).unwrap_or_default());
        let compound = prev.is_some_and(|m| {
            ["名詞", "接頭辞", "形状詞", "接尾辞"].contains(&m.pos[0].as_str())
                || ((m.is("動詞", "") || m.is("形容詞", ""))
                    && (m.form.starts_with("連用形") || m.form.starts_with("語幹")))
        });
        let starts = prev.is_none_or(|m| m.is("補助記号", "") || m.is("空白", ""));
        let voiced = !compound && matches!(fields.get(14), Some(&"濁音形" | &"半濁音形"));
        let unvoice = |s: String| if voiced { roman::unvoice(&s) } else { s };
        Self {
            surface: surface.to_string(),
            base: field(10),
            // UniDic has no reading for a long-vowel mark on its own.
            kana: field(20)
                .or_else(|| (surface == "ー").then(|| surface.to_string()))
                .map(unvoice),
            pron: field(9)
                .map(unvoice)
                .filter(|_| !(starts && surface == "は")),
            pos,
            form: field(5).unwrap_or_default(),
        }
    }

    fn is(&self, pos1: &str, pos2: &str) -> bool {
        self.pos[0] == pos1 && (pos2.is_empty() || self.pos[1] == pos2)
    }

    fn is_counter(&self) -> bool {
        self.pos[0] == "接尾辞" || self.pos[2] == "助数詞可能"
    }

    /// Katakana spelling for romanization, from the dictionary or from a kana surface.
    fn spelling(&self) -> Option<String> {
        match (&self.kana, &self.pron) {
            (Some(kana), Some(pron)) => Some(roman::spelling(kana, pron)),
            _ => self.kana.clone().or_else(|| {
                self.surface
                    .chars()
                    .all(is_kana)
                    .then(|| roman::katakana(&self.surface))
            }),
        }
    }
}

#[derive(PartialEq)]
enum Kind {
    Word,
    /// A verb, adjective or auxiliary with the auxiliaries and endings after it.
    Predicate,
    /// A numeral with the counter after it.
    Number,
}

struct Group {
    kind: Kind,
    morphemes: Vec<Morpheme>,
}

fn group(morphemes: Vec<Morpheme>) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let mut prefixes = Vec::new();
    for m in morphemes {
        // A prefix before a symbol has nothing to attach to (さ― is the particle さ).
        if !m.surface.chars().any(char::is_alphanumeric) && !prefixes.is_empty() {
            groups.push(Group {
                kind: Kind::Word,
                morphemes: std::mem::take(&mut prefixes),
            });
        }
        if m.is("接頭辞", "") {
            prefixes.push(m);
            continue;
        }
        if prefixes.is_empty() && groups.last().is_some_and(|g| g.takes(&m)) {
            groups.last_mut().unwrap().morphemes.push(m);
            continue;
        }
        let kind = if m.is("名詞", "数詞") {
            Kind::Number
        } else if m.is("動詞", "") || m.is("形容詞", "") || m.is("助動詞", "") {
            Kind::Predicate
        } else {
            Kind::Word
        };
        groups.push(Group {
            kind,
            morphemes: prefixes.drain(..).chain([m]).collect(),
        });
    }
    if !prefixes.is_empty() {
        groups.push(Group {
            kind: Kind::Word,
            morphemes: prefixes,
        });
    }
    groups
}

impl Group {
    fn takes(&self, m: &Morpheme) -> bool {
        let last = self.morphemes.last().unwrap();
        if m.is("補助記号", "") && ["っ", "ッ", "ー"].contains(&m.surface.as_str()) {
            return last.kana.is_some();
        }
        match self.kind {
            Kind::Number => last.is("名詞", "数詞") && (m.is("名詞", "数詞") || m.is_counter()),
            Kind::Predicate => {
                m.is("助動詞", "")
                    || (m.is("助詞", "接続助詞")
                        && ["て", "で", "ば", "ちゃ", "じゃ"].contains(&m.surface.as_str()))
                    || (m.is("接尾辞", "") && m.pos[1] != "形状詞的")
                    || (m.is("動詞", "非自立可能") && ["て", "で"].contains(&last.surface.as_str()))
                    || (m.is("形容詞", "非自立可能") && last.surface.ends_with('く'))
            }
            Kind::Word => m.is("接尾辞", "") && (last.is("名詞", "") || last.is("代名詞", "")),
        }
    }

    fn token(&self) -> Token {
        let surface: String = self.morphemes.iter().map(|m| m.surface.as_str()).collect();
        if !surface.chars().any(char::is_alphanumeric) {
            return Token {
                surface,
                ..Default::default()
            };
        }
        let (reading, roman, lemma) = match self.number() {
            Some(reading) => {
                let roman = roman::romanize(&roman::long_u(&roman::katakana(&reading)));
                (Some(reading), Some(roman), surface.clone())
            }
            None if !surface.chars().any(|c| is_kana(c) || is_kanji(c)) => {
                (None, Some(surface.clone()), surface.clone())
            }
            None => {
                // A word from READINGS at the start of the group replaces the morphemes it spans.
                let fixed = READINGS.iter().find_map(|(word, kana, pron)| {
                    let mut joined = String::new();
                    let n = self.morphemes.iter().position(|m| {
                        joined += &m.surface;
                        joined.len() >= word.len()
                    })?;
                    (joined == *word)
                        .then(|| (n + 1, kana.to_string(), roman::spelling(kana, pron)))
                });
                let (n, kana, spelling) = fixed.unwrap_or_default();
                let rest = &self.morphemes[n..];
                let kana = rest
                    .iter()
                    .map(|m| m.kana.clone())
                    .collect::<Option<String>>()
                    .map(|k| kana + &k);
                let spelling = rest
                    .iter()
                    .map(Morpheme::spelling)
                    .collect::<Option<String>>()
                    .map(|s| spelling + &s);
                let head = match self.kind {
                    Kind::Predicate => {
                        self.morphemes
                            .iter()
                            .position(|m| !m.is("接頭辞", ""))
                            .unwrap()
                            + 1
                    }
                    _ => self.morphemes.len(),
                };
                let lemma = self.morphemes[..head]
                    .iter()
                    .map(|m| m.base.as_ref().unwrap_or(&m.surface).as_str())
                    .collect();
                (
                    kana.map(|k| roman::hiragana(&k)),
                    spelling.map(|s| roman::romanize(&s)),
                    lemma,
                )
            }
        };
        let reading = reading.filter(|_| surface.chars().any(is_kanji));
        Token {
            surface,
            reading,
            roman,
            lemma: Some(lemma),
        }
    }

    /// The hiragana reading of a numeral group made of digits or kanji numerals.
    fn number(&self) -> Option<String> {
        if self.kind != Kind::Number {
            return None;
        }
        let start = self
            .morphemes
            .iter()
            .position(|m| m.is("名詞", "数詞"))
            .unwrap();
        let (prefixes, rest) = self.morphemes.split_at(start);
        let (counter, digits) = match rest.split_last() {
            Some((last, rest)) if last.is_counter() => (Some(last), rest),
            _ => (None, rest),
        };
        let digits: String = digits.iter().map(|m| m.surface.as_str()).collect();
        let n = number::parse(&digits)?;
        let prefix: Option<String> = prefixes.iter().map(|m| m.kana.clone()).collect();
        let read = match counter {
            None => number::read(n),
            Some(c) => number::read_counted(n, &c.surface).unwrap_or_else(|| {
                number::read(n) + &roman::hiragana(c.kana.as_deref().unwrap_or(""))
            }),
        };
        Some(roman::hiragana(&prefix?) + &read)
    }
}

/// Casual writing lengthens a vowel with a wave dash (ち～っと, 恥ずかしい～), which UniDic
/// takes for a symbol; after kana it is read as ー. Each is three bytes in UTF-8, so
/// positions in the line stay the same.
fn long_marks(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for c in line.chars() {
        let long = matches!(c, '～' | '〜') && out.chars().next_back().is_some_and(is_kana);
        out.push(if long { 'ー' } else { c });
    }
    out
}

fn is_kana(c: char) -> bool {
    matches!(c, 'ぁ'..='ゖ' | 'ァ'..='ヺ' | 'ー')
}

fn is_kanji(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '々')
}
