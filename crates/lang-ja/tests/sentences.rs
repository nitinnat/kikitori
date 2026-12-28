//! Needs the dictionary: `JA_DICT=path/to/system.dic cargo test -p lang-ja`.

use lang_ja::Japanese;
use types::{Analyzer, Token};

fn analyzer() -> Japanese {
    Japanese::open(std::env::var("JA_DICT").expect("JA_DICT must name the UniDic system.dic"))
        .unwrap()
}

/// Each token as surface/reading/roman, with - for none.
fn render(tokens: &[Token]) -> String {
    let none = |s: &Option<String>| s.clone().unwrap_or("-".into());
    let words: Vec<String> = tokens
        .iter()
        .map(|t| format!("{}/{}/{}", t.surface, none(&t.reading), none(&t.roman)))
        .collect();
    words.join(" ")
}

#[test]
fn sentences() {
    let cases = [
        ("食べました。", "食べました/たべました/tabemashita 。/-/-"),
        (
            "私は学生です",
            "私/わたし/watashi は/-/wa 学生/がくせい/gakusei です/-/desu",
        ),
        (
            "東京へ行きます",
            "東京/とうきょう/tōkyō へ/-/e 行きます/いきます/ikimasu",
        ),
        (
            "本を読んでいる",
            "本/ほん/hon を/-/o 読んでいる/よんでいる/yondeiru",
        ),
        (
            "ちょっと待ってください",
            "ちょっと/-/chotto 待ってください/まってください/mattekudasai",
        ),
        ("食べなかった", "食べなかった/たべなかった/tabenakatta"),
        (
            "見られたくない",
            "見られたくない/みられたくない/miraretakunai",
        ),
        ("言っちゃった", "言っちゃった/いっちゃった/itchatta"),
        ("読めば分かる", "読めば/よめば/yomeba 分かる/わかる/wakaru"),
        ("勉強する", "勉強/べんきょう/benkyō する/-/suru"),
        ("静かな部屋", "静か/しずか/shizuka な/-/na 部屋/へや/heya"),
        (
            "一緒に行こう",
            "一緒/いっしょ/issho に/-/ni 行こう/いこう/ikō",
        ),
        ("先生", "先生/せんせい/sensei"),
        ("いいね", "いい/-/ii ね/-/ne"),
        ("大きい", "大きい/おおきい/ōkii"),
        ("学校", "学校/がっこう/gakkō"),
        ("思う", "思う/おもう/omou"),
        ("抹茶", "抹茶/まっちゃ/matcha"),
        ("今夜", "今夜/こんや/kon'ya"),
        ("原因", "原因/げんいん/gen'in"),
        ("新聞", "新聞/しんぶん/shinbun"),
        ("散歩", "散歩/さんぽ/sanpo"),
        ("写真", "写真/しゃしん/shashin"),
        ("料理", "料理/りょうり/ryōri"),
        (
            "コーヒーを飲みたい",
            "コーヒー/-/kōhī を/-/o 飲みたい/のみたい/nomitai",
        ),
        ("パーティー", "パーティー/-/pātī"),
        ("ウォーター", "ウォーター/-/wōtā"),
        ("ティッシュ", "ティッシュ/-/tisshu"),
        ("ヴァイオリン", "ヴァイオリン/-/vaiorin"),
        ("こんにちは", "こんにちは/-/konnichiwa"),
        ("お茶", "お茶/おちゃ/ocha"),
        ("絶望的な", "絶望的/ぜつぼうてき/zetsubōteki な/-/na"),
        ("すげえな", "すげえ/-/sugē な/-/na"),
        ("知らねえよ", "知らねえ/しらねえ/shiranē よ/-/yo"),
        ("ねえよ", "ねえ/-/nē よ/-/yo"),
        ("だろ", "だろ/-/daro"),
        ("そうっす", "そう/-/sō っす/-/ssu"),
        ("はっ…", "はっ/-/ha …/-/-"),
        ("川に沿えば", "川/かわ/kawa に/-/ni 沿えば/そえば/soeba"),
        ("一人", "一人/ひとり/hitori"),
        ("二人で", "二人/ふたり/futari で/-/de"),
        ("一日", "一日/いちにち/ichinichi"),
        ("三本", "三本/さんぼん/sanbon"),
        ("百", "百/ひゃく/hyaku"),
        ("5年", "5年/ごねん/gonen"),
        ("100円", "100円/ひゃくえん/hyakuen"),
        ("4時", "4時/よじ/yoji"),
        ("3階", "3階/さんがい/sangai"),
        ("20歳", "20歳/はたち/hatachi"),
        ("2024年", "2024年/にせんにじゅうよねん/nisennijūyonen"),
        ("300", "300/-/sanbyaku"),
        ("ABCで", "ABC/-/ABC で/-/de"),
        ("こっから", "こっ/-/kok から/-/kara"),
        ("ち～っと", "ち～/-/chī っと/-/tto"),
        ("な〜に", "な〜に/-/nāni"),
        ("恥ずかしい～", "恥ずかしい～/はずかしいー/hazukashiī"),
        ("待ってー", "待ってー/まってー/mattē"),
        ("何～？", "何/なん/nan ～/-/- ？/-/-"),
    ];
    let ja = analyzer();
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|(line, expected)| {
            let got = render(&ja.analyze(line));
            (got != *expected).then(|| format!("{line}\n  expected {expected}\n  got      {got}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn lemmas() {
    let ja = analyzer();
    let cases = [
        ("食べました", "食べる"),
        ("すげえ", "すごい"),
        ("行こう", "行く"),
        ("読んでいる", "読む"),
        ("5年", "5年"),
    ];
    for (line, lemma) in cases {
        assert_eq!(ja.analyze(line)[0].lemma.as_deref(), Some(lemma), "{line}");
    }
}
