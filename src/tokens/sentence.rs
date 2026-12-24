//! Local sentence-boundary evidence. Keep the punctuation and all text
//! offsets intact: spelling and grammar rules still see the components.
use super::Token;

fn initial(t: &Token) -> bool {
    t.raw.len() == 1 && t.raw.as_bytes()[0].is_ascii_uppercase()
}

pub(super) fn new_subject(t: &Token) -> bool {
    t.space && (t.has("PRP_S") || matches!(t.lower.as_str(), "the" | "these" | "those"))
}

fn parenthetic(a: &str, b: &str) -> bool {
    matches!((a, b), ("e", "g") | ("i", "e"))
}

// A leading dot attached to a technical label in a comma-separated
// list is not a second punctuation mark terminating the sentence.
pub(super) fn dot_label(ts: &[Token], i: usize) -> bool {
    matches!((&ts[..i], &ts[i..]), ([..,comma],[dot,label,..]) if
        comma.raw=="," && dot.space && !label.space
        && (2..=8).contains(&label.raw.chars().count())
        && (label.raw.bytes().all(|c|c.is_ascii_uppercase())
            || label.raw.chars().all(|c| !c.is_ascii() && c.is_alphabetic())))
}

// A pair of consecutive chess coordinates after a numbered turn. Do
// not remove the boundary between a number and an ordinary sentence.
fn coordinates(ts: &[Token]) -> bool {
    let [a, b, c, d, ..] = ts else { return false };
    let file = |t: &Token| matches!(t.raw.as_bytes(), [b'a'..=b'h']);
    let rank = |t: &Token| !t.space && matches!(t.raw.as_bytes(), [b'1'..=b'8']);
    a.space && file(a) && rank(b) && c.space && file(c) && rank(d)
}

pub(super) fn internal_dot(ts: &[Token], i: usize) -> bool {
    let [before @ .., last] = &ts[..i] else {
        return false;
    };
    let [next, right @ ..] = &ts[i + 1..] else {
        return false;
    };
    if super::number(last) && coordinates(&ts[i + 1..]) {
        return true;
    }
    // An internal dot requires the second dot too, so "I. He ..." is
    // not joined just because the next sentence starts with a capital.
    if !next.space
        && right
            .first()
            .is_some_and(|dot| dot.raw == "." && !dot.space)
        && (initial(last) && initial(next) || parenthetic(&last.lower, &next.lower))
    {
        return true;
    }
    if let [prefix @ .., first, dot] = before {
        if !last.space && !dot.space && dot.raw == "." {
            if parenthetic(&first.lower, &last.lower) {
                return true;
            }
            if initial(first) && initial(last) {
                // A sentence-initial prepositional phrase can introduce
                // a subject. A finished predicate followed by a pronoun
                // instead needs the usual capitalization check.
                let introduction = matches!(prefix, [.., p, det] if p.first && p.has("IN") && det.has("DT"))
                    || matches!(prefix,[.., p] if p.first && p.has("IN"));
                return matches!(next.raw, "," | ";" | ":")
                    || next.space
                        && next.raw.starts_with(char::is_lowercase)
                        && (!new_subject(next) || introduction);
            }
        }
    }
    // A surname initial following a first name, unlike "option B."
    if initial(last)
        && last.space
        && !last.first
        && before
            .last()
            .is_some_and(|name| name.has("NNP") && name.raw.starts_with(char::is_uppercase))
    {
        return next.raw == ","
            || next.space
                && next.raw.starts_with(char::is_lowercase)
                && (next.has("VB") || next.has("MD") || next.has("IN") || next.has("CC"));
    }
    false
}

// A service name can include an exclamation point before a purpose
// infinitive. A shouted name followed by a new clause remains separate.
pub(super) fn brand_mark(ts: &[Token], i: usize) -> bool {
    matches!((&ts[..i],&ts[i..]),([.., verb, name],[mark,to,base,..])
        if !name.first && !mark.space && name.has("NNP")
        && verb.readings.iter().any(|r| r.pos.starts_with("VB")
            && matches!(r.lemma.as_str(),"use"|"visit"|"open"|"search"))
        && to.space && to.raw=="to" && base.space && base.has("VB"))
}

// A quoted question may itself be the subject of an outside verb.
// Require the opening quote and the outside modal + infinitive; do
// not merge a new sentence with a fresh subject into dialogue.
pub(super) fn quoted_subject(ts: &[Token], i: usize) -> bool {
    let [modal, verb, ..] = &ts[i + 1..] else {
        return false;
    };
    if !modal.has("MD") || !verb.readings.iter().any(|r| r.pos == "VB") {
        return false;
    }
    ts[..i]
        .iter()
        .rev()
        .take(32)
        .find(|t| matches!(t.raw, "\"" | "“" | "”"))
        .is_some_and(|open| {
            matches!((open.raw, ts[i].raw), ("\"", "\"") | ("“", "”")) && (open.first || open.space)
        })
}
