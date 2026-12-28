//! Needs a model and its prompt: `TRANSLATE_CONFIG=config.json cargo test --release -p
//! translate -- --ignored`, where `config.json` is the `translation` object of an installed
//! pack's manifest (`cargo run -p packs --example pack -- manifest ja-en <dir>`).
//!
//! A line of one or two syllables used to get a chat reply asking for the text (issue #33).

use translate::{Config, Llama};
use types::Translator;

#[test]
#[ignore]
fn interjections_get_a_short_answer() {
    let path = std::env::var("TRANSLATE_CONFIG").expect("TRANSLATE_CONFIG must name a config");
    let config: Config = serde_json::from_reader(std::fs::File::open(path).unwrap()).unwrap();
    let mut translator = Llama::open(config).unwrap();
    for line in [
        "え", "ん", "は", "よ", "わ", "む", "や", "え、", "はあ", "ぐ", "ふ", "う",
    ] {
        let answer = translator.translate(line, &[]).unwrap();
        let words = answer.split_whitespace().count();
        assert!((1..=3).contains(&words), "{line} gave {answer:?}");
    }
}
