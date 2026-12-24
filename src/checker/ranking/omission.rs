//! Break ties between single edits using the current occurrence. The
//! spelling graph includes a capitalized version of ordinary nouns: that
//! alone is not evidence for a place or a person.
use super::{Lexicon, Token};
use crate::Speller;

fn interior(input: &[u8], candidate: &[u8]) -> bool {
    if candidate.len() != input.len() + 1
        || candidate.first() != input.first()
        || candidate.last() != input.last()
    {
        return false;
    }
    let i = input
        .iter()
        .zip(candidate)
        .take_while(|(a, b)| a == b)
        .count();
    i < input.len() && input[i..] == candidate[i + 1..]
}

fn swap(input: &[u8], candidate: &[u8]) -> bool {
    if input.len() != candidate.len() {
        return false;
    }
    let i = input
        .iter()
        .zip(candidate)
        .take_while(|(a, b)| a == b)
        .count();
    i + 1 < input.len()
        && input[i] == candidate[i + 1]
        && input[i + 1] == candidate[i]
        && input[i + 2..] == candidate[i + 2..]
}

fn proper(lex: &Lexicon, speller: &Speller, word: &str) -> bool {
    speller.frequency(word).is_some()
        && (!speller.accepts(&word.to_ascii_lowercase())
            || lex
                .analyze(word)
                .iter()
                .any(|r| r.pos.starts_with("NNP") && r.lemma.starts_with(char::is_uppercase)))
}

pub(in crate::checker) fn english(
    lex: &Lexicon,
    speller: &Speller,
    prev: Option<&Token>,
    t: &Token,
    next: Option<&Token>,
    choices: &mut [String],
) {
    let raw = t.raw;
    if choices.len() < 2
        || !(4..=24).contains(&raw.len())
        || !raw.as_bytes()[0].is_ascii_alphabetic()
        || !raw.as_bytes()[1..].iter().all(u8::is_ascii_lowercase)
    {
        return;
    }
    let first = &choices[0];
    if !first.bytes().all(|b| b.is_ascii_alphabetic()) || interior(raw.as_bytes(), first.as_bytes())
    {
        return;
    }
    let left = prev.filter(|p| !p.last && !t.first && t.space);
    let right = next.filter(|n| !t.last && n.space && !n.first);
    let title = raw.as_bytes()[0].is_ascii_uppercase();
    let transposed = swap(raw.as_bytes(), first.as_bytes());
    // Never dislodge another plausible name just because it is shorter.
    if title && (t.first || proper(lex, speller, first)) {
        return;
    }
    let plural = raw.ends_with('s')
        && (left.is_some_and(|l| {
            l.has("CD") && !matches!(l.lower.as_str(), "one" | "1")
                || matches!(
                    l.lower.as_str(),
                    "many" | "several" | "both" | "these" | "those"
                )
        }) || right.is_some_and(|r| matches!(r.lower.as_str(), "were" | "are")));
    let first_frequency = if title {
        None
    } else {
        speller.frequency(first)
    };
    let nominal = left.is_some_and(|p| p.has("DT") || p.has("PRP$") || p.has("JJ") || p.has("IN"));
    // A lost silent g breaks a complete spelling unit. A swap or
    // substitution may produce an unrelated noun instead. Require
    // the exact insertion and an already generated dictionary entry.
    if !title {
        if let Some((stem, suffix)) = raw.rsplit_once("ht") {
            if (stem.ends_with('i') || stem.ends_with("ou") || stem.ends_with("au"))
                && matches!(
                    suffix,
                    "" | "s" | "ly" | "er" | "est" | "en" | "ing" | "ful"
                )
            {
                let mut restored = raw.to_owned();
                restored.insert(stem.len(), 'g');
                if let Some(pos) = choices.iter().position(|word| word == &restored) {
                    choices[..=pos].rotate_right(1);
                    return;
                }
            }
        }
    }
    let mut best = None;
    for (i, form) in choices.iter().take(10).enumerate().skip(1) {
        if !interior(raw.as_bytes(), form.as_bytes())
            || !form.bytes().all(|b| b.is_ascii_alphabetic())
        {
            continue;
        }
        if title {
            if proper(lex, speller, form) && (!transposed || left.is_some_and(|p| p.has("IN"))) {
                best = Some(i);
                break;
            }
            continue;
        }
        let Some(freq) = speller.frequency(form) else {
            continue;
        };
        let Some(leader) = first_frequency else {
            continue;
        };
        // Strong agreement evidence can beat a more frequent singular
        // rival. Otherwise retain a transposition or a repeated letter.
        if plural && !first.ends_with('s') && lex.analyze(form).iter().any(|r| r.pos == "NNS") {
            best = Some(i);
            break;
        }
        if transposed || first.len() > raw.len() || freq.saturating_add(1) < leader {
            continue;
        }
        let tags = lex.analyze(form);
        let fits = nominal
            && tags
                .iter()
                .any(|r| matches!(r.pos.as_str(), "NN" | "NN:UN" | "NNS"))
            || raw.ends_with('d')
                && form.ends_with("ed")
                && left.is_some_and(|p| p.has("RB") || p.has("VBD"))
                && tags.iter().any(|r| matches!(r.pos.as_str(), "VBN" | "VBD"))
            || left.is_some_and(|l| l.has("CD")) && tags.iter().any(|r| r.pos == "CD");
        if fits && (raw.len() >= 5 || freq >= leader) {
            best = Some(i);
            break;
        }
    }
    if let Some(i) = best {
        choices[..=i].rotate_right(1);
    }
}
