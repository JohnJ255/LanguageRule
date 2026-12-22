//! Adjacent verbatim duplicates, not similar phrases or intentional refrains.
use crate::{Finding, Token};

const MIN_WORDS: usize = 6;
const MIN_LETTERS: usize = 30;
const BREAK: [char; 4] = ['\r', '\n', '\u{2028}', '\u{2029}'];

fn prose(sentence: &[Token]) -> bool {
    let [body @ .., dot] = sentence else {
        return false;
    };
    if body.len() < MIN_WORDS
        || dot.raw != "."
        || dot.space
        || !body[0].raw.starts_with(char::is_uppercase)
    {
        return false;
    }
    let mut words = 0;
    let mut letters = 0;
    let mut lowercase = false;
    for t in body {
        if t.raw == "," {
            continue;
        }
        if !t.raw.starts_with(char::is_alphabetic) || !t.raw.ends_with(char::is_alphabetic) {
            return false;
        }
        for c in t.raw.chars() {
            if c.is_alphabetic() {
                letters += 1;
                lowercase |= c.is_lowercase();
            } else if !matches!(c, '-' | '‐' | '‑' | '\'' | '’') {
                return false;
            }
        }
        words += 1;
    }
    lowercase && words >= MIN_WORDS && letters >= MIN_LETTERS
}

pub(crate) fn check(text: &str, tokens: &[Token], ru: bool, out: &mut Vec<Finding>) {
    let mut previous = None;
    let mut end = 0;
    let mut dialogue = false;
    let mut quoted = false;
    for sentence in tokens.split_inclusive(|t| t.last) {
        let (Some(first), Some(last)) = (sentence.first(), sentence.last()) else {
            continue;
        };
        let gap = &text[end..first.start];
        end = last.end;
        if gap.contains(BREAK) {
            dialogue = false;
        }
        dialogue |= matches!(first.raw, "—" | "–" | "-");
        // A quotation or line of dialogue can contain several complete
        // sentences with no quotation marks on the inner sentences.
        let inside = quoted;
        for t in sentence {
            match t.raw {
                "«" | "„" | "“" | "‘" => quoted = true,
                "»" | "”" | "’" => quoted = false,
                "\"" | "'" => quoted = !quoted,
                _ => {}
            }
        }
        let current = &text[first.start..end];
        if inside || quoted || dialogue || !prose(sentence) || current.contains(BREAK) {
            previous = None;
            continue;
        }
        if gap == " " && previous == Some(current) {
            out.push(Finding::new(
                first.start..end,
                "LR_REPEATED_SENTENCE",
                "REPETITIONS_STYLE",
                if ru { "Повторы" } else { "Repetitions" },
                if ru {
                    "Предложение полностью повторяет предыдущее. Проверьте, намеренный ли это повтор."
                } else {
                    "This sentence repeats the previous one verbatim. Check whether the repetition is intentional."
                },
                vec![],
            ));
        }
        previous = Some(current);
    }
}
