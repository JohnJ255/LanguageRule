//! Project only the local noun phrase, without changing the token stream.
//! A modifier may be separated from its head by two further attributes.
//! The same projected head participates in licensing and in repair.
use crate::Token;

fn horizontal(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}'))
}

fn modifier(t: &Token) -> bool {
    // A participle with a past-tense reading can start a predicate. Only
    // pass it when context already supports adjectival use.
    t.has("JJ") || t.has("VBG") || t.has("VBN") && !t.has("VBD")
}

pub(in crate::checker) fn following<'a, 's>(
    text: &str,
    token: &Token,
    rest: &'a [Token<'s>],
    adjacent: Option<&'a Token<'s>>,
) -> Option<&'a Token<'s>> {
    if token.last {
        return None;
    }
    let mut end = token.end;
    for t in rest.iter().take(3) {
        if t.first
            || !t.space
            || !horizontal(&text[end..t.start])
            || t.has("PCT")
            || t.has("DT")
            || t.has("PRP")
            || t.has("IN")
            || t.has("CC")
            || t.has("MD")
            || t.has("TO")
            || t.has("VBZ") && !t.has("NNS")
        {
            break;
        }
        if t.has("NN") && !t.has("NNP") {
            return Some(t);
        }
        if t.last || !modifier(t) {
            break;
        }
        end = t.end;
    }
    // No independent head: keep the immediate context for phrasal
    // verbs, standalone nouns, predicative uses and number expressions.
    adjacent
}
