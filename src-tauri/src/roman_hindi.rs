//! Render Hindi speech in the Latin script used in everyday Hinglish.

use regex::Regex;
use std::sync::LazyLock;

static DEVANAGARI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\u{0900}-\u{0963}\u{0971}-\u{097f}][\u{0900}-\u{0963}\u{0971}-\u{097f}\u{200c}\u{200d}]*|[\u{0964}-\u{096f}]")
        .expect("valid Devanagari expression")
});

pub(crate) fn format_output(text: &str, enabled: bool) -> std::borrow::Cow<'_, str> {
    if !enabled {
        return text.into();
    }
    DEVANAGARI.replace_all(text, |captures: &regex::Captures<'_>| {
        romanize(&captures[0])
    })
}

struct Syllable {
    onset: String,
    consonants: usize,
    vowel: &'static str,
    implicit: bool,
    ending: &'static str,
}

fn romanize(word: &str) -> String {
    if let Some(spelling) = common_spelling(word) {
        return spelling.into();
    }
    if let Some(digit) = word.chars().next().filter(|c| ('०'..='९').contains(c)) {
        return char::from_u32('0' as u32 + digit as u32 - '०' as u32)
            .expect("a decimal digit")
            .to_string();
    }

    let mut letters = word
        .chars()
        .filter(|c| !matches!(c, '\u{200c}' | '\u{200d}'))
        .peekable();
    let mut syllables = Vec::<Syllable>::new();
    let mut onset = String::new();
    let mut cluster_size = 0;
    while let Some(letter) = letters.next() {
        let (vowel, implicit) = if let Some(sound) = consonant(letter) {
            let has_nukta = letters.next_if_eq(&'़').is_some();
            onset.push_str(if has_nukta {
                with_nukta(letter, sound)
            } else {
                sound
            });
            cluster_size += 1;
            if letters.next_if_eq(&'्').is_some() {
                continue;
            }
            match letters.next_if(|c| vowel_sign(*c).is_some()) {
                Some('ा') if letters.peek().is_none() => ("a", false),
                Some(sign) => (vowel_sign(sign).expect("validated vowel sign"), false),
                None => ("a", true),
            }
        } else if let Some(vowel) = independent_vowel(letter) {
            (vowel, false)
        } else {
            let fallback = deunicode::deunicode_char(letter).unwrap_or("").trim();
            if !fallback.is_empty() {
                onset.push_str(fallback);
            }
            continue;
        };
        let ending = match letters.next_if(|c| matches!(c, 'ं' | 'ँ' | 'ः')) {
            Some('ः') => "h",
            Some('ं' | 'ँ')
                if letters
                    .peek()
                    .is_some_and(|c| matches!(c, 'प' | 'फ' | 'ब' | 'भ' | 'म')) =>
            {
                "m"
            }
            Some('ं' | 'ँ') => "n",
            _ => "",
        };
        syllables.push(Syllable {
            onset: std::mem::take(&mut onset),
            consonants: cluster_size,
            vowel,
            implicit,
            ending,
        });
        cluster_size = 0;
    }

    if syllables.len() > 1 && onset.is_empty() {
        let last = syllables.last_mut().expect("at least two syllables");
        let retain_cluster_vowel =
            last.consonants > 1 && last.onset.ends_with(['y', 'r', 'l', 'v']);
        if last.implicit && last.ending.is_empty() && !retain_cluster_vowel {
            last.vowel = "";
        }
    }
    // Drop an internal schwa between sounded vowels when the next onset is
    // a single consonant. Walk backwards so adjacent schwas are not both lost.
    if syllables.len() > 2 {
        for index in (1..syllables.len() - 1).rev() {
            let current = &syllables[index];
            let next = &syllables[index + 1];
            if current.implicit
                && current.ending.is_empty()
                && current.consonants == 1
                && !syllables[index - 1].vowel.is_empty()
                && !next.vowel.is_empty()
                && next.consonants == 1
            {
                syllables[index].vowel = "";
            }
        }
    }

    let mut result = String::new();
    for syllable in syllables {
        result.push_str(&syllable.onset);
        result.push_str(syllable.vowel);
        result.push_str(syllable.ending);
    }
    result.push_str(&onset);
    result
}

fn common_spelling(word: &str) -> Option<&'static str> {
    // Conventional Roman Hindi spellings and English words already present
    // phonetically in the transcript. Apply these only to whole source words.
    Some(match word {
        "हेलो" | "हैलो" => "Hello",
        "हाय" => "Hi",
        "हिंदी" | "हिन्दी" => "Hindi",
        "मैं" => "main",
        "में" => "mein",
        "नहीं" => "nahi",
        "हाँ" | "हां" => "haan",
        "हूँ" | "हूं" => "hoon",
        "हैं" => "hain",
        "जी" => "ji",
        "अच्छा" => "achha",
        "भाई" => "bhai",
        "थोड़ी" | "थोड़ी" => "thodi",
        "थोड़ा" | "थोड़ा" => "thoda",
        "थोड़े" | "थोड़े" => "thode",
        "वर्क" => "work",
        "वर्किंग" => "working",
        "कंप्लीट" | "कम्प्लीट" => "complete",

        "इश्यू" | "इश्यु" | "इशू" | "इशु" => "issue",

        "इश्यूज़" | "इश्यूज़" | "इश्यूज" | "इशूज़" | "इशूज़" | "इशूज" => {
            "issues"
        }
        "फिक्स" | "फ़िक्स" | "फ़िक्स" => "fix",
        "ऐप" => "app",
        "अपडेट" => "update",
        "डाउनलोड" => "download",
        "अपलोड" => "upload",
        "फाइल" | "फ़ाइल" | "फ़ाइल" => "file",
        "फोल्डर" | "फ़ोल्डर" | "फ़ोल्डर" => "folder",
        "प्रोजेक्ट" => "project",
        "प्रॉब्लम" => "problem",
        "बग" => "bug",
        "कोड" => "code",
        "टेस्ट" => "test",
        "मॉडल" => "model",
        "ऑफिस" | "ऑफ़िस" | "ऑफ़िस" => "office",
        "मीटिंग" => "meeting",
        "ईमेल" => "email",
        "।" | "॥" => ".",
        "ॐ" => "om",

        "क्लीन" => "clean",
        "क्लीनअप" => "cleanup",
        "शेयर" => "share",
        "सेव" => "save",
        "फीडबैक" | "फ़ीडबैक" | "फ़ीडबैक" => "feedback",
        "सर्वर" => "server",
        "कमांड" | "कमाण्ड" => "command",
        "फंक्शन" | "फ़ंक्शन" | "फ़ंक्शन" => "function",
        "लॉग" => "log",
        "लॉग्स" => "logs",
        "डिबग" => "debug",
        "बिल्ड" => "build",
        "रिलीज" | "रिलीज़" | "रिलीज़" => "release",
        "रिपोर्ट" => "report",
        _ => return None,
    })
}

fn consonant(c: char) -> Option<&'static str> {
    Some(match c {
        'क' => "k",
        'ख' => "kh",
        'ग' => "g",
        'घ' => "gh",
        'ङ' => "ng",
        'च' => "ch",
        'छ' => "chh",
        'ज' => "j",
        'झ' => "jh",
        'ञ' => "ny",
        'ट' | 'त' => "t",
        'ठ' | 'थ' => "th",
        'ड' | 'द' => "d",
        'ढ' | 'ध' => "dh",
        'ण' | 'न' | 'ऩ' => "n",
        'प' => "p",
        'फ' => "ph",
        'ब' => "b",
        'भ' => "bh",
        'म' => "m",
        'य' | 'य़' => "y",
        'र' | 'ऱ' => "r",
        'ल' | 'ळ' | 'ऴ' => "l",
        'व' => "v",
        'श' | 'ष' => "sh",
        'स' => "s",
        'ह' => "h",
        'क़' => "q",
        'ख़' => "kh",
        'ग़' => "gh",
        'ज़' => "z",
        'ड़' => "r",
        'ढ़' => "rh",
        'फ़' => "f",
        _ => return None,
    })
}

fn with_nukta(c: char, default: &'static str) -> &'static str {
    match c {
        'क' => "q",
        'ज' => "z",
        'ड' => "r",
        'ढ' => "rh",
        'फ' => "f",
        _ => default,
    }
}

fn independent_vowel(c: char) -> Option<&'static str> {
    Some(match c {
        'अ' => "a",
        'आ' => "aa",
        'इ' => "i",
        'ई' => "ee",
        'उ' => "u",
        'ऊ' => "oo",
        'ऋ' | 'ॠ' => "ri",
        'ऌ' | 'ॡ' => "li",
        'ए' | 'ऍ' | 'ऎ' => "e",
        'ऐ' => "ai",
        'ओ' | 'ऑ' | 'ऒ' => "o",
        'औ' => "au",
        _ => return None,
    })
}

fn vowel_sign(c: char) -> Option<&'static str> {
    Some(match c {
        'ा' => "aa",
        'ि' => "i",
        'ी' => "ee",
        'ु' => "u",
        'ू' => "oo",
        'ृ' | 'ॄ' => "ri",
        'ॢ' | 'ॣ' => "li",
        'े' | 'ॅ' | 'ॆ' => "e",
        'ै' => "ai",
        'ो' | 'ॉ' | 'ॊ' => "o",
        'ौ' => "au",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_the_reported_sentence_in_hinglish() {
        assert_eq!(
            format_output("हेलो आप क्या कर रहे", true),
            "Hello aap kya kar rahe"
        );
        assert_eq!(
            format_output("Hello, are you working? आप कैसे हैं?", true),
            "Hello, are you working? aap kaise hain?"
        );
    }

    #[test]
    fn keeps_other_scripts_and_converts_hindi_punctuation() {
        assert_eq!(
            format_output("I called at 5:30. नमस्ते। १२३ नमस्कार! 中文", true),
            "I called at 5:30. namaste. 123 namaskaar! 中文"
        );
        assert_eq!(format_output("हिंदी में बोलना है।", false), "हिंदी में बोलना है।");
    }

    #[test]
    fn removes_common_silent_vowels_without_dropping_letters() {
        assert_eq!(
            format_output("आपका सपना पूरा करना है।", true),
            "aapka sapna poora karna hai."
        );
        assert_eq!(
            format_output("मैं बोल रहा हूँ। ज़रूर!", true),
            "main bol raha hoon. zaroor!"
        );
    }

    #[test]
    fn preserves_english_words_in_naturally_spelled_hinglish() {
        assert_eq!(
            format_output("वर्क पूरा कंप्लीट करो जब तक सब इश्यूज़ फिक्स नहीं हो जाते", true),
            "work poora complete karo jab tak sab issues fix nahi ho jaate"
        );
        assert_eq!(
            format_output("मैं थोड़ी देर बाद खेलता हूँ। हेलो भाई!", true),
            "main thodi der baad khelta hoon. Hello bhai!"
        );
        assert_eq!(
            format_output("Please share the file. काम पूरा करो।", true),
            "Please share the file. kaam poora karo."
        );
    }

    #[test]
    fn restores_english_loanwords_across_hindi_spellings() {
        assert_eq!(
            format_output("सब इशूज़ फिक्स करो और कोड पूरा क्लीन कर दो", true),
            "sab issues fix karo aur code poora clean kar do"
        );
        assert_eq!(
            format_output("इशू, इश्यू, इशूज़, इश्यूज़", true),
            "issue, issue, issues, issues"
        );
    }
}
