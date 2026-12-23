//! Local evidence that prevents an ambiguous noun from starting a
//! correction inside an identifier, a name group or a coordinated verb.
use super::Token;

fn component(t: &Token) -> bool {
    t.raw.len() >= 2 && t.raw.bytes().all(|b| b.is_ascii_lowercase())
}

// Preserve tokens (and thus spelling checks and offsets). A single dot
// between words may be a missing space. Require a handle or a second
// separator in a contiguous lower-case identifier.
pub(super) fn identifier_dot(ts: &[Token], i: usize) -> bool {
    let [before @ .., left] = &ts[..i] else {
        return false;
    };
    let [right, after @ ..] = &ts[i + 1..] else {
        return false;
    };
    if right.space || !component(left) || !component(right) {
        return false;
    }
    !left.space
        && (matches!(before, [.., at] if at.raw == "@")
            || matches!(before, [.., first, dot] if dot.raw == "." && !dot.space && component(first)))
        || matches!(after, [dot, last, ..] if dot.raw == "." && !dot.space && !last.space && component(last))
}

fn titled(t: &Token) -> bool {
    let mut chars = t.raw.chars();
    chars.next().is_some_and(char::is_uppercase)
        && t.raw.chars().count() > 1
        && chars.all(char::is_lowercase)
        && (t.has("NNP") || t.readings.is_empty())
}

fn named(left: &[Token], t: &Token, right: &[Token]) -> bool {
    if !t.has("NNP") || !titled(t) || !t.has("NN:U") || !t.has("VB") {
        return false;
    }
    let Some(prev) = left.last() else {
        return false;
    };
    let Some(next) = right.first() else {
        return false;
    };
    // A multi-word name, or a series with two other names.
    titled(prev) || titled(next)
        || (prev.raw == "," && next.raw == ","
            && matches!(left, [.., item, _] if titled(item))
            && matches!(right, [_, item, ..] if titled(item)))
        // Proper modifier in "of Name production of ...", not an
        // arbitrary capital in front of a verb.
        || (prev.has("IN") && next.has("NN") && !next.has("VB")
            && matches!(right, [_, of, ..] if of.lower == "of"))
        || (prev.has("JJ") && next.has("PCT")
            && matches!(left, [.., link, _] if matches!(link.lower.as_str(), "is" | "are" | "was" | "were")))
}

fn coordinated(left: &[Token], t: &Token, right: &[Token]) -> bool {
    // A second present-tense predicate shares a subject. A noun list
    // ("we sell tea and coffee") has no unambiguous first predicate.
    matches!(left, [.., subject, verb, join] if subject.has("PRP_S")
        && verb.has("VBP") && !verb.has("NN")
        && matches!(join.lower.as_str(), "and" | "or"))
        && t.has("VBP")
        && t.has("NN")
        && right.first().is_some_and(|w| w.has("RB") && !w.has("NN"))
}

pub(super) fn disambiguate(ts: &mut [Token]) {
    for sentence in ts.split_inclusive_mut(|t| t.last) {
        for i in 1..sentence.len() {
            let (left, rest) = sentence.split_at_mut(i);
            let (t, right) = rest.split_first_mut().unwrap();
            if named(left, t, right) {
                t.prefer(|tag| tag.starts_with("NNP"));
            } else if coordinated(left, t, right) {
                t.prefer(|tag| tag == "VBP");
            }
        }
    }
}
