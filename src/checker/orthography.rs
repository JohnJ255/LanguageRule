//! Exceptions to isolated-word spelling, evaluated per occurrence. These
//! predicates must not change readings or whitelist a token in other contexts.
use crate::{Lexicon, Speller, Token};

fn titled(word: &str, cyrillic: bool) -> bool {
    let mut letters = word.chars();
    let Some(first) = letters.next() else {
        return false;
    };
    if cyrillic {
        matches!(first, 'А'..='Я' | 'Ё') && letters.all(|c| matches!(c, 'а'..='я' | 'ё'))
    } else {
        first.is_ascii_uppercase() && letters.all(|c| c.is_ascii_lowercase())
    }
}

fn name_anchor(token: &Token, ru: bool) -> bool {
    if !titled(token.raw, ru) || token.raw.chars().count() < 3 {
        return false;
    }
    if ru {
        return token.readings.iter().any(|r| {
            r.pos.starts_with("NN:Name:")
                || r.pos.starts_with("NN:Patr:")
                || r.pos.starts_with("NN:Fam:")
        });
    }
    // Don't take determiners, pronouns or adjective readings for given
    // names simply because the token is sentence-initial.
    token.has("NNP") && token.readings.iter().all(|r| r.pos.starts_with("NN"))
}

fn acronym(s: &str) -> bool {
    (2..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_uppercase())
}

fn latin_label(s: &str) -> bool {
    // Either an acronym or a brand with at least two distinct stems.
    if acronym(s) {
        return true;
    }
    let Some((split, _)) = s
        .char_indices()
        .skip(1)
        .find(|(_, c)| c.is_ascii_uppercase())
    else {
        return false;
    };
    split >= 3 && s.len() - split >= 3 && titled(&s[..split], false) && titled(&s[split..], false)
}

pub(super) fn name(text: &str, tokens: &[Token], i: usize, ru: bool) -> bool {
    let t = &tokens[i];
    if !t.raw.starts_with(char::is_uppercase) || !t.original_readings().is_empty() {
        return false;
    }
    let mut adjacent = i
        .checked_sub(1)
        .map(|j| &tokens[j])
        .filter(|p| !t.first && &text[p.end..t.start] == " ")
        .into_iter()
        .chain(
            tokens
                .get(i + 1)
                .filter(|n| !t.last && &text[t.end..n.start] == " "),
        );
    if ru && t.raw.bytes().all(|b| b.is_ascii_alphabetic()) {
        // A local switch of alphabet is evidence only inside Russian
        // prose. A lone title-cased word or a mixed-script typo is not.
        if !(latin_label(t.raw)
            || (t.raw.len() >= 3
                && titled(t.raw, false)
                && adjacent.any(|n| acronym(n.raw) || (n.raw.len() >= 3 && titled(n.raw, false)))))
        {
            return false;
        }
        return tokens[..i]
            .iter()
            .rev()
            .take(4)
            .take_while(|p| !p.last)
            .chain(tokens[i + 1..].iter().take(4).take_while(|n| !n.first))
            .any(|word| {
                !word.readings.is_empty()
                    && word.lower.starts_with(|c| matches!(c, 'а'..='я' | 'ё'))
            });
    }
    (4..=40).contains(&t.raw.chars().count())
        && titled(t.raw, ru)
        && adjacent.any(|n| name_anchor(n, ru))
}

// English noun + participle as a single premodifier. A hyphen and two
// dictionary hits alone do not license a compound. Keep a spelling alert
// for unknown components, decomposed adverbs and missing nominal heads.
// Another hyphenated dictionary entry may be an unrelated participle;
// preserve spelling suggestions for solid and open compounds instead.
pub(super) fn modifier(lex: &Lexicon, speller: &Speller, word: &str, head: &Token) -> bool {
    let Some((noun, participle)) = word.split_once('-') else {
        return false;
    };
    if !head.has("NN")
        || head.has("NNP")
        || noun.len() < 3
        || participle.len() < 3
        || !participle.bytes().all(|b| b.is_ascii_lowercase())
        || !(noun.bytes().all(|b| b.is_ascii_lowercase()) || titled(noun, false))
        || !speller.accepts(noun)
        || !speller.accepts(participle)
    {
        return false;
    }
    let base = lex.analyze(&noun.to_ascii_lowercase());
    base.iter()
        .any(|r| matches!(r.pos.as_str(), "NN" | "NN:U" | "NN:UN"))
        && !(noun.ends_with("ly") && base.iter().any(|r| r.pos == "RB"))
        && lex
            .analyze(participle)
            .iter()
            .any(|r| matches!(r.pos.as_str(), "VBN" | "VBG"))
}
