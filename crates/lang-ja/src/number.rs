//! Readings of numbers written in digits or kanji, and of the common counters after them,
//! in hiragana.

const DIGITS: [&str; 10] = [
    "",
    "いち",
    "に",
    "さん",
    "よん",
    "ご",
    "ろく",
    "なな",
    "はち",
    "きゅう",
];

/// The value of a numeral such as "300", "３００", "三百" or "二〇二四".
pub fn parse(s: &str) -> Option<u64> {
    let (mut total, mut section, mut current) = (0, 0, 0);
    for c in s.chars() {
        let digit = match c {
            '0'..='9' => Some(c as u64 - '0' as u64),
            '０'..='９' => Some(c as u64 - '０' as u64),
            _ => "〇一二三四五六七八九"
                .chars()
                .position(|d| d == c)
                .map(|d| d as u64),
        };
        if let Some(d) = digit {
            current = current * 10 + d;
            continue;
        }
        match c {
            '十' | '百' | '千' => {
                let unit = match c {
                    '十' => 10,
                    '百' => 100,
                    _ => 1000,
                };
                section += current.max(1) * unit;
                current = 0;
            }
            '万' | '億' | '兆' => {
                let unit: u64 = match c {
                    '万' => 10_000,
                    '億' => 100_000_000,
                    _ => 1_000_000_000_000,
                };
                total += (section + current).max(1) * unit;
                section = 0;
                current = 0;
            }
            _ => return None,
        }
    }
    Some(total + section + current)
}

pub fn read(n: u64) -> String {
    if n == 0 {
        return "ぜろ".into();
    }
    let mut out = String::new();
    for (i, unit) in ["ちょう", "おく", "まん", ""].iter().enumerate() {
        let group = n / 10u64.pow(4 * (3 - i as u32)) % 10_000;
        if group > 0 {
            out += &read_group(group);
            out += unit;
        }
    }
    out
}

fn read_group(n: u64) -> String {
    let (thousands, hundreds, tens, ones) = (n / 1000, n / 100 % 10, n / 10 % 10, n % 10);
    let mut out = String::new();
    out += match thousands {
        0 => "",
        1 => "せん",
        3 => "さんぜん",
        8 => "はっせん",
        d => DIGITS[d as usize],
    };
    if thousands > 1 && thousands != 3 && thousands != 8 {
        out += "せん";
    }
    out += match hundreds {
        0 => "",
        1 => "ひゃく",
        3 => "さんびゃく",
        6 => "ろっぴゃく",
        8 => "はっぴゃく",
        d => DIGITS[d as usize],
    };
    if hundreds > 1 && ![3, 6, 8].contains(&hundreds) {
        out += "ひゃく";
    }
    if tens > 1 {
        out += DIGITS[tens as usize];
    }
    if tens > 0 {
        out += "じゅう";
    }
    out + DIGITS[ones as usize]
}

/// The reading of `n` followed by `counter`, or `None` for a counter with no rule here, in
/// which case the dictionary's reading of the counter is used after `read(n)`.
pub fn read_counted(n: u64, counter: &str) -> Option<String> {
    let num = read(n);
    let ends = |s: &str| num.ends_with(s);
    let swap = |from: &str, to: &str| format!("{}{to}", &num[..num.len() - from.len()]);
    let small = |list: &[(u64, &str)]| {
        list.iter()
            .find(|(k, _)| *k == n)
            .map(|(_, r)| r.to_string())
    };

    // Counters whose first sound changes after 1, 6, 8, 10 and 100 (a small っ), and after ん.
    let (plain, geminated, after_n, geminates): (&str, &str, &str, &[&str]) = match counter {
        "本" => (
            "ほん",
            "ぽん",
            "ぼん",
            &["いち", "ろく", "はち", "じゅう", "ひゃく"],
        ),
        "匹" => (
            "ひき",
            "ぴき",
            "びき",
            &["いち", "ろく", "はち", "じゅう", "ひゃく"],
        ),
        "杯" => (
            "はい",
            "ぱい",
            "ばい",
            &["いち", "ろく", "はち", "じゅう", "ひゃく"],
        ),
        "分" => (
            "ふん",
            "ぷん",
            "ぷん",
            &["いち", "ろく", "はち", "じゅう", "ひゃく"],
        ),
        "回" => (
            "かい",
            "かい",
            "かい",
            &["いち", "ろく", "はち", "じゅう", "ひゃく"],
        ),
        "階" => (
            "かい",
            "かい",
            "がい",
            &["いち", "ろく", "はち", "じゅう", "ひゃく"],
        ),
        "個" => (
            "こ",
            "こ",
            "こ",
            &["いち", "ろく", "はち", "じゅう", "ひゃく"],
        ),
        "歳" | "才" => ("さい", "さい", "さい", &["いち", "はち", "じゅう"]),
        "冊" => ("さつ", "さつ", "さつ", &["いち", "はち", "じゅう"]),
        "人" => {
            return Some(match n {
                1 => "ひとり".into(),
                2 => "ふたり".into(),
                _ if ends("よん") => swap("よん", "よにん"),
                _ => num + "にん",
            });
        }
        "日" => {
            let days = [
                (2, "ふつか"),
                (3, "みっか"),
                (4, "よっか"),
                (5, "いつか"),
                (6, "むいか"),
                (7, "なのか"),
                (8, "ようか"),
                (9, "ここのか"),
                (10, "とおか"),
                (14, "じゅうよっか"),
                (20, "はつか"),
                (24, "にじゅうよっか"),
            ];
            return Some(small(&days).unwrap_or(num + "にち"));
        }
        "時" => {
            return Some(match () {
                _ if ends("よん") => swap("よん", "よじ"),
                _ if ends("なな") => swap("なな", "しちじ"),
                _ if ends("きゅう") => swap("きゅう", "くじ"),
                _ => num + "じ",
            });
        }
        "年" => {
            return Some(if ends("よん") {
                swap("よん", "よねん")
            } else {
                num + "ねん"
            });
        }
        "円" => {
            return Some(if ends("よん") {
                swap("よん", "よえん")
            } else {
                num + "えん"
            });
        }
        "月" if n <= 12 => {
            let months = [(4, "しがつ"), (7, "しちがつ"), (9, "くがつ")];
            return Some(small(&months).unwrap_or(num + "がつ"));
        }
        _ => return None,
    };
    if n == 20 && counter == "歳" {
        return Some("はたち".into());
    }
    if let Some(end) = geminates.iter().find(|e| ends(e)) {
        let stem = &end[..end.len() - end.chars().last().unwrap().len_utf8()];
        return Some(swap(end, &format!("{stem}っ{geminated}")));
    }
    if ends("ん") && !ends("よん") {
        return Some(num + after_n);
    }
    Some(num + plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_numbers() {
        let cases = [
            ("0", "ぜろ"),
            ("5", "ご"),
            ("10", "じゅう"),
            ("19", "じゅうきゅう"),
            ("100", "ひゃく"),
            ("300", "さんびゃく"),
            ("600", "ろっぴゃく"),
            ("800", "はっぴゃく"),
            ("1000", "せん"),
            ("3000", "さんぜん"),
            ("2024", "にせんにじゅうよん"),
            ("10000", "いちまん"),
            ("百", "ひゃく"),
            ("三百", "さんびゃく"),
            ("二〇二四", "にせんにじゅうよん"),
            ("三千七百万", "さんぜんななひゃくまん"),
            ("１００億", "ひゃくおく"),
        ];
        for (s, reading) in cases {
            assert_eq!(read(parse(s).unwrap()), reading, "{s}");
        }
    }

    #[test]
    fn reads_counters() {
        let cases = [
            (1, "本", "いっぽん"),
            (3, "本", "さんぼん"),
            (4, "本", "よんほん"),
            (10, "本", "じゅっぽん"),
            (1000, "本", "せんぼん"),
            (3, "分", "さんぷん"),
            (5, "分", "ごふん"),
            (6, "回", "ろっかい"),
            (3, "階", "さんがい"),
            (8, "歳", "はっさい"),
            (20, "歳", "はたち"),
            (1, "人", "ひとり"),
            (2, "人", "ふたり"),
            (4, "人", "よにん"),
            (14, "人", "じゅうよにん"),
            (2, "日", "ふつか"),
            (1, "日", "いちにち"),
            (4, "時", "よじ"),
            (9, "時", "くじ"),
            (5, "年", "ごねん"),
            (4, "年", "よねん"),
            (4, "月", "しがつ"),
        ];
        for (n, counter, reading) in cases {
            assert_eq!(read_counted(n, counter).unwrap(), reading, "{n}{counter}");
        }
    }
}
