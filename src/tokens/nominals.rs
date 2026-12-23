//! Local English noun groups that need more evidence than a greedy noun scan.
//! Look for a separate head and a phrase boundary before assigning any role.
use super::Token;

fn adverb(t: &Token) -> bool {
    t.has("RB")
        && !t.has("IN")
        && !matches!(t.lower.as_str(), "not" | "n't")
        && (!t.has("CC") || matches!(t.lower.as_str(), "otherwise" | "now"))
}

fn modifier(t: &Token) -> bool {
    !t.has("IN")
        && !t.has("DT")
        && !t.has("PRP")
        && (t.has("JJ")
            || t.has("CD")
            || t.has("VBG")
            || t.has("VBN") && !t.has("VBZ") && !t.has("VBP"))
}

fn noun(t: &Token) -> bool {
    t.has("NN") && !t.has("PRP") && !t.has("IN") && !t.has("RB") && !t.has("MD")
}

// At most two adverbs before an adjective or participle. Also accept
// "highly efficient and well tested" but not "nearly dark outside":
// the final head must be a separate noun, outside the modifier chain.
fn attributes(tail: &[Token]) -> Option<usize> {
    let mut i = tail.iter().take(2).take_while(|t| adverb(t)).count();
    // In "unusually lovely garden" the second adverb candidate can
    // itself be the last adjective. Do not consume the actual head.
    if i == 2
        && modifier(&tail[1])
        && tail.get(2).is_some_and(noun)
        && !tail.get(3).is_some_and(noun)
    {
        return Some(2);
    }
    if !modifier(tail.get(i)?) {
        return None;
    }
    i += 1;
    if matches!(tail.get(i)?.lower.as_str(), "and" | "or") {
        i += 1;
        i += tail[i..].iter().take(2).take_while(|t| adverb(t)).count();
        if !modifier(tail.get(i)?) {
            return None;
        }
        i += 1;
    }
    // An additional prenominal adjective can itself have a noun sense.
    if modifier(tail.get(i)?) && tail.get(i + 1).is_some_and(noun) {
        i += 1;
    }
    noun(tail.get(i)?).then_some(i)
}

fn governs(t: &Token) -> bool {
    t.has("IN") && !t.has("CC") || matches!(t.lower.as_str(), "for" | "after" | "before")
}

pub(super) fn possessive(left: &[Token], tokens: &[Token]) -> Option<usize> {
    let (det, tail) = tokens.split_first()?;
    if !det.has("PRP$") || det.has("PRP_O") {
        return None;
    }
    let len = tail
        .iter()
        .take(9)
        .take_while(|t| !t.first && t.space)
        .count();
    let tail = &tail[..len];
    let first = tail.first()?;
    let prev = left.last().filter(|_| !det.first);
    let governed = prev.is_some_and(governs);
    // Negation normally points to an omitted apostrophe. Only allow it
    // inside a governed or coordinated NP if there is a separate noun
    // after the modifier, not just "its not working [today]".
    if first.lower == "not"
        && (governed || prev.is_some_and(|t| matches!(t.lower.as_str(), "and" | "or")))
    {
        let i = 1 + attributes(&tail[1..])?;
        let head = &tail[i];
        if !head.has("VB") && !head.has("NNP") && !head.has("JJ") {
            return Some(left.len() + 1 + i);
        }
        return None;
    }
    if first.has("VBG")
        && governed
        && !first.has("NN")
        && (first.last
            || matches!(tail, [_, adv, ..] if adverb(adv)
            && !adv.has("NN") && (adv.last || tail.get(2).is_none())))
    {
        // A gerund can head the complement of a preposition without a
        // dictionary noun reading. Do not invent one for XML tag tests.
        return Some(left.len() + 1);
    }
    if !adverb(first) && !first.has("VBG") && !first.has("VBN") {
        return None;
    }
    let i = attributes(tail)?;
    let head = &tail[i];
    if (first.has("VBG") || first.has("VBN")) && !governed {
        // In "its moving boxes", an omitted apostrophe is possible.
        // Require a coordinate or absolute NP and an independent predicate.
        let introductory = prev.is_some_and(|p| matches!(p.raw, "," | "and" | "or"));
        if !introductory
            || !tail
                .get(i + 1)
                .is_some_and(|v| v.has("VBD") || v.has("VBP") || v.has("MD"))
        {
            return None;
        }
    }
    if head.has("VBD") || head.has("VBN") && !head.has("JJ") {
        return None;
    }
    Some(left.len() + 1 + i)
}

// "The covers of history books fell" contains a complete second noun
// group, not a singular predicate "books". A following finite verb can
// confirm it even after one short prepositional adjunct. Without such
// evidence keep "the quality of paper varies" available to grammar rules.
fn plural_complement(left: &[Token], t: &Token, right: &[Token]) -> bool {
    let [.., subject, of, attr] = left else {
        return false;
    };
    if !t.has("VBZ")
        || !subject.has("NNS")
        || of.lower != "of"
        || of.first
        || attr.first
        || t.first
        || !noun(attr)
        || attr.has("NNS")
    {
        return false;
    }
    let len = right.iter().take(6).take_while(|w| !w.first).count();
    let mut tail = &right[..len];
    if attr.has("VBG") && attr.has("JJ") && (t.last || tail.first().is_some_and(|n| n.has("PCT"))) {
        return true;
    }
    if let [prep, det, ..] = tail {
        if governs(prep) && det.has("DT") {
            let i = 2 + usize::from(matches!(tail, [_, _, adj, n, ..] if adj.has("JJ") && noun(n)));
            if tail.get(i).is_some_and(noun) {
                tail = &tail[i + 1..];
            }
        }
    }
    let separated = tail.first().is_some_and(|n| adverb(n) && !n.has("VB"));
    tail.get(usize::from(separated)).is_some_and(|v| {
        v.has("VBD") || v.has("MD") || v.has("VBP") && (separated || !v.has("JJ") && !v.has("NN"))
    })
}

pub(super) fn disambiguate(tokens: &mut [Token]) {
    for i in 0..tokens.len() {
        let (left, rest) = tokens.split_at_mut(i);
        let (word, right) = rest.split_first_mut().unwrap();
        if word.has("NNS") && plural_complement(left, word, right) {
            word.prefer(|tag| tag == "NNS");
        }
        if !word.has("PRP$") || word.has("PRP_O") {
            continue;
        }
        let [attr, next, tail @ ..] = right else {
            continue;
        };
        if attr.first || next.first {
            continue;
        }
        // "its remarkably silly plot": the second RB candidate is
        // attributive, not an adverb modifying a predicative adjective.
        if adverb(attr)
            && adverb(next)
            && next.has("JJ")
            && tail
                .first()
                .is_some_and(|h| !h.first && noun(h) && !h.has("JJ") && !h.has("VBD"))
        {
            next.prefer(|tag| tag == "JJ");
        }
        // An ordinal can be the entire head in an apposition, an
        // adjective before a noun, or an adverb elsewhere.
        if attr.lower == "first" && attr.has("JJ") {
            if next.lower == "ever" || noun(next) {
                attr.prefer(|tag| tag == "JJ");
            } else if next.has("NN:UN") && next.has("JJ") && next.has("IN") {
                next.prefer(|tag| tag.starts_with("NN"));
            } else if next.has("IN")
                && !word.first
                && left
                    .last()
                    .is_some_and(|p| matches!(p.raw, "," | "—" | "("))
            {
                attr.prefer(|tag| tag.starts_with("NN"));
            }
        }
    }
}

// An uppercase acronym may have the readings of a pronoun; in that
// case choosing a singular predicate after it erases a counted head.
pub(super) fn counted_acronym(before: &Token, word: &Token, next: &Token) -> bool {
    matches!(
        before.lower.as_str(),
        "many" | "few" | "several" | "various"
    ) && !word.first
        && !next.first
        && word.has("PRP")
        && word.has("NN:U")
        && word.raw.len() >= 2
        && word.raw.bytes().all(|b| b.is_ascii_uppercase())
        && next.has("NNS")
}

// "many metal and wooden boxes" vs "many box and several crates".
// When a second quantifier introduces a separate noun phrase, an
// ambiguous singular noun cannot borrow its neighbour's number.
pub(super) fn coordinated(tail: &[Token]) -> Option<usize> {
    let attr = |t: &Token| (noun(t) || modifier(t)) && !t.has("NNS") && !t.has("CC");
    let first = tail.first()?;
    if !attr(first) {
        return None;
    }
    let mut i = 1;
    let series = tail.get(i)?.raw == "," && attr(tail.get(i + 1)?);
    if series {
        i += 2;
        i += usize::from(tail.get(i)?.raw == ",");
    }
    if !matches!(tail.get(i)?.lower.as_str(), "and" | "or") {
        return None;
    }
    i += 1;
    let split = tail.get(i)?.lower == "some";
    if split {
        if !first.has("JJ")
            || !tail.get(i + 1)?.has("JJ")
            || !noun(tail.get(i + 2)?)
            || tail.get(i + 2)?.has("NNS")
        {
            return None;
        }
        i += 1;
    }
    let second = tail.get(i)?;
    if !attr(second)
        && !(second.readings.is_empty()
            && second.lower.contains('-')
            && second
                .lower
                .split('-')
                .all(|s| !s.is_empty() && s.chars().all(char::is_alphabetic)))
    {
        return None;
    }
    i += 1;
    if second.has("JJ") && attr(tail.get(i)?) {
        i += 1;
    }
    let plural = tail.get(i)?;
    let list_end =
        (series || split) && (plural.last || tail.get(i + 1).is_some_and(|p| p.has("PCT")));
    if !plural.has("NNS")
        || plural.has("VBZ")
            && !list_end
            && !tail
                .get(i + 1)
                .is_some_and(|v| v.has("VBD") || v.has("MD") || v.has("VBP"))
    {
        return None;
    }
    Some(i + 1)
}
