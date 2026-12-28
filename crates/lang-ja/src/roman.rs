//! Modified Hepburn romanization of katakana.
//!
//! Long vowels are written with a macron (ā ī ū ē ō) where the spelling has ー. `spelling`
//! decides where that is: え+い and い+い stay "ei" and "ii" (sensei, ii), while o+u, o+o,
//! u+u, a+a and e+e become ō, ū, ā and ē where the dictionary pronounces them long.

#[rustfmt::skip]
const TABLE: &[(&str, &str)] = &[
    ("キャ", "kya"), ("キュ", "kyu"), ("キョ", "kyo"),
    ("シャ", "sha"), ("シュ", "shu"), ("ショ", "sho"), ("シェ", "she"),
    ("チャ", "cha"), ("チュ", "chu"), ("チョ", "cho"), ("チェ", "che"),
    ("ニャ", "nya"), ("ニュ", "nyu"), ("ニョ", "nyo"),
    ("ヒャ", "hya"), ("ヒュ", "hyu"), ("ヒョ", "hyo"),
    ("ミャ", "mya"), ("ミュ", "myu"), ("ミョ", "myo"),
    ("リャ", "rya"), ("リュ", "ryu"), ("リョ", "ryo"),
    ("ギャ", "gya"), ("ギュ", "gyu"), ("ギョ", "gyo"),
    ("ジャ", "ja"), ("ジュ", "ju"), ("ジョ", "jo"), ("ジェ", "je"),
    ("ヂャ", "ja"), ("ヂュ", "ju"), ("ヂョ", "jo"),
    ("ビャ", "bya"), ("ビュ", "byu"), ("ビョ", "byo"),
    ("ピャ", "pya"), ("ピュ", "pyu"), ("ピョ", "pyo"),
    ("ファ", "fa"), ("フィ", "fi"), ("フェ", "fe"), ("フォ", "fo"), ("フュ", "fyu"),
    ("ウィ", "wi"), ("ウェ", "we"), ("ウォ", "wo"),
    ("ヴァ", "va"), ("ヴィ", "vi"), ("ヴェ", "ve"), ("ヴォ", "vo"),
    ("ティ", "ti"), ("ディ", "di"), ("トゥ", "tu"), ("ドゥ", "du"), ("デュ", "dyu"),
    ("ツァ", "tsa"), ("ツィ", "tsi"), ("ツェ", "tse"), ("ツォ", "tso"),
    ("ア", "a"), ("イ", "i"), ("ウ", "u"), ("エ", "e"), ("オ", "o"),
    ("カ", "ka"), ("キ", "ki"), ("ク", "ku"), ("ケ", "ke"), ("コ", "ko"),
    ("サ", "sa"), ("シ", "shi"), ("ス", "su"), ("セ", "se"), ("ソ", "so"),
    ("タ", "ta"), ("チ", "chi"), ("ツ", "tsu"), ("テ", "te"), ("ト", "to"),
    ("ナ", "na"), ("ニ", "ni"), ("ヌ", "nu"), ("ネ", "ne"), ("ノ", "no"),
    ("ハ", "ha"), ("ヒ", "hi"), ("フ", "fu"), ("ヘ", "he"), ("ホ", "ho"),
    ("マ", "ma"), ("ミ", "mi"), ("ム", "mu"), ("メ", "me"), ("モ", "mo"),
    ("ヤ", "ya"), ("ユ", "yu"), ("ヨ", "yo"),
    ("ラ", "ra"), ("リ", "ri"), ("ル", "ru"), ("レ", "re"), ("ロ", "ro"),
    ("ワ", "wa"), ("ヰ", "i"), ("ヱ", "e"), ("ヲ", "o"),
    ("ガ", "ga"), ("ギ", "gi"), ("グ", "gu"), ("ゲ", "ge"), ("ゴ", "go"),
    ("ザ", "za"), ("ジ", "ji"), ("ズ", "zu"), ("ゼ", "ze"), ("ゾ", "zo"),
    ("ダ", "da"), ("ヂ", "ji"), ("ヅ", "zu"), ("デ", "de"), ("ド", "do"),
    ("バ", "ba"), ("ビ", "bi"), ("ブ", "bu"), ("ベ", "be"), ("ボ", "bo"),
    ("パ", "pa"), ("ピ", "pi"), ("プ", "pu"), ("ペ", "pe"), ("ポ", "po"),
    ("ヴ", "vu"),
    ("ァ", "a"), ("ィ", "i"), ("ゥ", "u"), ("ェ", "e"), ("ォ", "o"),
    ("ャ", "ya"), ("ュ", "yu"), ("ョ", "yo"), ("ヮ", "wa"),
];

pub fn katakana(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'ぁ'..='ゖ' => char::from_u32(c as u32 + 0x60).unwrap(),
            _ => c,
        })
        .collect()
}

pub fn hiragana(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'ァ'..='ヶ' => char::from_u32(c as u32 - 0x60).unwrap(),
            _ => c,
        })
        .collect()
}

/// Combines a word's kana spelling with its pronunciation from the dictionary (both
/// katakana): ー where the pronunciation lengthens a vowel (but not い), and the pronounced
/// ワ, エ, オ for the particles written ハ, ヘ, ヲ.
pub fn spelling(kana: &str, pron: &str) -> String {
    if kana.chars().count() != pron.chars().count() {
        return kana.to_string();
    }
    let mut out = String::new();
    let mut vowel = ' ';
    for (k, p) in kana.chars().zip(pron.chars()) {
        let c = match (k, p) {
            ('ア', 'ー') if vowel == 'a' => 'ー',
            ('ウ', 'ー') if matches!(vowel, 'o' | 'u') => 'ー',
            ('エ', 'ー') if vowel == 'e' => 'ー',
            ('オ', 'ー') if vowel == 'o' => 'ー',
            ('ハ', 'ワ') | ('ヘ', 'エ') | ('ヲ', 'オ') => p,
            _ => k,
        };
        if let Some(v) = roman_of(c).and_then(|r| r.chars().last()) {
            vowel = v;
        }
        out.push(c);
    }
    out
}

/// Lengthens う after o and u, for readings made up here rather than taken from the
/// dictionary (numbers), where that is always a long vowel.
pub fn long_u(kana: &str) -> String {
    let mut out = String::new();
    let mut vowel = ' ';
    for c in kana.chars() {
        let c = if c == 'ウ' && matches!(vowel, 'o' | 'u') {
            'ー'
        } else {
            c
        };
        if let Some(v) = roman_of(c).and_then(|r| r.chars().last()) {
            vowel = v;
        }
        out.push(c);
    }
    out
}

/// Removes the voicing marks from the first kana: ガワ becomes カワ, ポン becomes ホン.
pub fn unvoice(kana: &str) -> String {
    let mut chars = kana.chars();
    let first = chars.next().map(|c| match c {
        'ガ' | 'ギ' | 'グ' | 'ゲ' | 'ゴ' | 'ザ' | 'ジ' | 'ズ' | 'ゼ' | 'ゾ' | 'ダ' | 'ヂ'
        | 'ヅ' | 'デ' | 'ド' | 'バ' | 'ビ' | 'ブ' | 'ベ' | 'ボ' => {
            char::from_u32(c as u32 - 1).unwrap()
        }
        'パ' | 'ピ' | 'プ' | 'ペ' | 'ポ' => char::from_u32(c as u32 - 2).unwrap(),
        _ => c,
    });
    first.into_iter().chain(chars).collect()
}

fn roman_of(c: char) -> Option<&'static str> {
    let mut buf = [0; 4];
    let s: &str = c.encode_utf8(&mut buf);
    TABLE.iter().find(|(k, _)| *k == s).map(|(_, r)| *r)
}

/// Romanizes katakana (hiragana is accepted too). Characters that are not kana pass through.
pub fn romanize(kana: &str) -> String {
    let chars: Vec<char> = katakana(kana).chars().collect();
    let mut syllables: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let two: String = chars[i..chars.len().min(i + 2)].iter().collect();
        if let Some((_, r)) = TABLE
            .iter()
            .find(|(k, _)| k.chars().count() == 2 && two == *k)
        {
            syllables.push(r.to_string());
            i += 2;
        } else {
            syllables.push(match roman_of(chars[i]) {
                Some(r) => r.to_string(),
                None => chars[i].to_string(),
            });
            i += 1;
        }
    }

    let mut out = String::new();
    for (i, s) in syllables.iter().enumerate() {
        let next = syllables.get(i + 1).map(String::as_str).unwrap_or("");
        match s.as_str() {
            // At the end, left for the caller, who may double the start of the next word.
            "ッ" if next.is_empty() => out.push('ッ'),
            "ッ" => out.extend(geminate(next)),
            "ン" => {
                out.push('n');
                if next.starts_with(['a', 'i', 'u', 'e', 'o', 'y']) {
                    out.push('\'');
                }
            }
            "ー" => {
                if let Some(v) = out.pop() {
                    out.push(macron(v));
                }
            }
            _ => out.push_str(s),
        }
    }
    out
}

/// The consonant a small っ adds before `next`: k for "ka", t for "chi".
pub fn geminate(next: &str) -> Option<char> {
    match next.chars().next()? {
        'c' => Some('t'),
        c if c.is_ascii_alphabetic() && !"aiueon".contains(c) => Some(c),
        _ => None,
    }
}

fn macron(v: char) -> char {
    match v {
        'a' => 'ā',
        'i' => 'ī',
        'u' => 'ū',
        'e' => 'ē',
        'o' => 'ō',
        _ => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn romanizes() {
        let cases = [
            ("たべました", "tabemashita"),
            ("しんぶん", "shinbun"),
            ("さんぽ", "sanpo"),
            ("せんぱい", "senpai"),
            ("こんや", "kon'ya"),
            ("きんえん", "kin'en"),
            ("まっちゃ", "matcha"),
            ("いっしょ", "issho"),
            ("がっこう", "gakkou"),
            ("ちょっと", "chotto"),
            ("ふじさん", "fujisan"),
            ("じゃあね", "jaane"),
            ("ぢゃ", "ja"),
            ("つづく", "tsuzuku"),
            ("コーヒー", "kōhī"),
            ("ラーメン", "rāmen"),
            ("パーティー", "pātī"),
            ("フォーク", "fōku"),
            ("ヴァイオリン", "vaiorin"),
            ("ウォーター", "wōtā"),
            ("チェック", "chekku"),
            ("ティッシュ", "tisshu"),
            ("トーキョー", "tōkyō"),
            ("スゲー", "sugē"),
            ("あっ", "aッ"),
            ("っ", "ッ"),
            ("ABC", "ABC"),
        ];
        for (kana, roman) in cases {
            assert_eq!(romanize(kana), roman, "{kana}");
        }
    }

    #[test]
    fn spells() {
        let cases = [
            ("トウキョウ", "トーキョー", "tōkyō"),
            ("センセイ", "センセー", "sensei"),
            ("イイ", "イー", "ii"),
            ("オオキイ", "オーキー", "ōkii"),
            ("オモウ", "オモウ", "omou"),
            ("イウ", "イウ", "iu"),
            ("イウ", "ユー", "iu"),
            ("ネエ", "ネー", "nē"),
            ("オカアサン", "オカーサン", "okāsan"),
            ("スウガク", "スーガク", "sūgaku"),
            ("ハ", "ワ", "wa"),
            ("ヘ", "エ", "e"),
            ("ヲ", "オ", "o"),
            ("コンニチハ", "コンニチワ", "konnichiwa"),
        ];
        for (kana, pron, roman) in cases {
            assert_eq!(romanize(&spelling(kana, pron)), roman, "{kana}");
        }
        assert_eq!(romanize(&long_u("ジュウキュウ")), "jūkyū");
        assert_eq!(romanize(&long_u("サンビャク")), "sanbyaku");
        assert_eq!(unvoice("ガワ"), "カワ");
        assert_eq!(unvoice("ポン"), "ホン");
        assert_eq!(unvoice("ブ"), "フ");
    }
}
