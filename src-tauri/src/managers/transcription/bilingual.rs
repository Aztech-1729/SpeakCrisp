//! Match text heard by both recognizers before replacing a phonetic spelling.

use deunicode::deunicode;
use regex::Regex;
use std::sync::LazyLock;

static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{L}\p{M}]+(?:['’][\p{L}\p{M}]+)*").expect("valid word regex"));

struct Word<'a> {
    text: &'a str,
    start: usize,
    end: usize,
    key: String,
}

fn words(text: &str) -> Vec<Word<'_>> {
    WORD.find_iter(text)
        .map(|m| Word {
            text: m.as_str(),
            start: m.start(),
            end: m.end(),
            key: consonants(m.as_str()),
        })
        .collect()
}

fn consonants(text: &str) -> String {
    // The short Devanagari vowels used in loanwords (as in वॉट) do not
    // carry a nasal consonant. The default Unicode romanisation adds one.
    let spelling = text
        .replace('ॉ', "ो")
        .replace('ॅ', "े")
        .replace('ऑ', "ओ")
        .replace('ऍ', "ए");
    let roman = deunicode(&spelling).to_ascii_lowercase();
    let mut key = String::new();
    for ascii in roman.bytes().filter(u8::is_ascii_lowercase) {
        let sound = match ascii {
            b'a' | b'e' | b'i' | b'o' | b'u' | b'h' => continue,
            b'v' => 'w',
            b'q' => 'k',
            other => char::from(other),
        };
        if !key.ends_with(sound) {
            key.push(sound);
        }
    }
    key
}

/// Common Hindi grammar words are poor evidence for English. Their consonants
/// can match an English decoder's guess even when the Hindi reading is clear.
fn is_hindi_grammar_word(word: &str) -> bool {
    matches!(
        word,
        "आप" | "आपका"
            | "उनका"
            | "उसका"
            | "इनका"
            | "का"
            | "की"
            | "के"
            | "को"
            | "कर"
            | "करो"
            | "करना"
            | "किया"
            | "क्या"
            | "जब"
            | "तक"
            | "तब"
            | "तो"
            | "था"
            | "थी"
            | "थे"
            | "नहीं"
            | "पूरा"
            | "पूरी"
            | "पूरे"
            | "मैं"
            | "में"
            | "यह"
            | "ये"
            | "वह"
            | "वो"
            | "सब"
            | "से"
            | "है"
            | "हैं"
            | "हो"
            | "हूँ"
            | "हूं"
    )
}

/// A Hindi model can spell English phonetically in Devanagari. Require
/// distinct Hindi grammar words before its text can overturn an English fallback.
pub(super) fn has_hindi_grammar(text: &str) -> bool {
    let mut markers = WORD
        .find_iter(text)
        .map(|word| word.as_str())
        .filter(|word| is_hindi_grammar_word(word));
    markers
        .next()
        .is_some_and(|first| markers.any(|word| word != first))
}

/// The English-only model may hallucinate words on Hindi audio. Use its text
/// only for a sequence the Hindi model also heard, aligned in word order.
pub(super) fn combine(hindi: &str, english: &str) -> String {
    let native = words(hindi);
    let latin = words(english);
    let mut result = String::with_capacity(hindi.len());
    let (mut position, mut next_latin, mut copied) = (0, 0, 0);
    while position < native.len() {
        if is_hindi_grammar_word(native[position].text) {
            position += 1;
            continue;
        }
        let mut best = None;
        for start in next_latin..latin.len() {
            let sequence = native[position..]
                .iter()
                .zip(&latin[start..])
                .take_while(|(a, b)| {
                    !is_hindi_grammar_word(a.text) && !a.key.is_empty() && a.key == b.key
                });
            let (count, evidence, devanagari) =
                sequence.fold((0, 0, 0), |(count, evidence, devanagari), (a, _)| {
                    (
                        count + 1,
                        evidence + a.key.len(),
                        devanagari + usize::from(a.text.chars().any(is_devanagari)),
                    )
                });
            if devanagari >= 2 && evidence >= 6 && best.is_none_or(|(_, longest)| count > longest) {
                best = Some((start, count));
            }
        }
        let Some((start, count)) = best else {
            position += 1;
            continue;
        };
        if position == 0 && start == 0 && count == native.len() && count == latin.len() {
            return english.trim().to_string();
        }
        result.push_str(&hindi[copied..native[position].start]);
        result.push_str(&english[latin[start].start..latin[start + count - 1].end]);
        copied = native[position + count - 1].end;
        position += count;
        next_latin = start + count;
    }
    result.push_str(&hindi[copied..]);
    result
}

pub(super) fn is_devanagari(c: char) -> bool {
    ('\u{0900}'..='\u{097f}').contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_hindi_grammar_from_english_written_phonetically() {
        assert!(has_hindi_grammar("सारा काम हो चुका है क्या"));
        assert!(has_hindi_grammar("हेलो क्या कर रहे हो आप"));
        assert!(!has_hindi_grammar("हेलो, आर यू वर्किंग टुडे"));
        assert!(!has_hindi_grammar("हेलो भाई"));
        assert!(!has_hindi_grammar("हाँ हाँ"));
    }

    #[test]
    fn restores_english_spelling_when_both_models_heard_the_words() {
        assert_eq!(
            combine(
                "वॉट आर यू डूइंग आर यू वर्किंग",
                "What are you doing? Are you working?"
            ),
            "What are you doing? Are you working?"
        );
    }

    #[test]
    fn retains_hindi_around_the_english_phrase() {
        assert_eq!(
            combine("नमस्ते, वॉट आर यू डूइंग? ठीक है।", "What are you doing?"),
            "नमस्ते, What are you doing? ठीक है।"
        );
        assert_eq!(
            combine("आप क्या कर रहे हैं?", "What are you doing?"),
            "आप क्या कर रहे हैं?"
        );
    }

    #[test]
    fn does_not_rewrite_hindi_grammar_from_english_decoder_guesses() {
        let hindi = "वर्क पूरा कंप्लीट करो जब तक सब इश्यूज़ फिक्स नहीं हो जाते";
        assert_eq!(
            combine(hindi, "Work complete karo jab tak sub issues fix"),
            hindi
        );
        assert_eq!(
            combine(
                "जब तक वॉट आर यू डूइंग नहीं समझ आए",
                "Jab tak what are you doing"
            ),
            "जब तक what are you doing नहीं समझ आए"
        );
    }
}
