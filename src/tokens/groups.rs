//! Add a second layer of groups without erasing the local POS chunks.
//! Use compatible readings of the entire phrase, never separate votes
//! for case, number and gender.
use super::{Language, Reading, Token};

// Look for one complete, contiguous dotted unit after a quantity.
// Internal dots are never sentence stops. The last dot can still end
// a sentence, even when the next subject lacks its initial capital.
pub(super) fn rate_dot(ts: &[Token], i: usize) -> bool {
    for back in [2, 4, 6] {
        let Some(start) = i.checked_sub(back) else {
            continue;
        };
        let Some([count, a, dot, b, dot2, c, dot3]) = ts.get(start..start + 7) else {
            continue;
        };
        if !(super::number(count) || count.has("CD"))
            || !matches!(
                (a.lower.as_str(), b.lower.as_str(), c.lower.as_str()),
                ("m" | "k", "p", "h") | ("m", "p", "g") | ("r", "p", "m") | ("b", "p", "m")
            )
            || [dot, dot2, dot3].iter().any(|d| d.raw != ".")
            || ts[start + 2..start + 7].iter().any(|t| t.space)
        {
            continue;
        }
        return back < 6
            || ts.get(i + 1).is_some_and(|t| {
                t.has("PCT")
                    || t.raw.starts_with(char::is_lowercase)
                        && (t.has("IN") || t.has("CC") || t.has("RB"))
            });
    }
    false
}

// A period after a reference label or an abbreviated unit is not a
// sentence boundary when the reference or measured noun follows.
pub(super) fn abbreviation(prefix: &[Token], next: &Token) -> bool {
    let Some((label, before)) = prefix.split_last() else {
        return false;
    };
    // Clock notation: a number and two attached initials. Only the
    // internal dot is unconditional; the final dot can close a sentence.
    if matches!(label.lower.as_str(), "a" | "p")
        && next.lower == "m"
        && !next.space
        && before.last().is_some_and(super::number)
    {
        return true;
    }
    if label.lower == "m"
        && !label.space
        && matches!(before, [.., time, half, dot] if super::number(time)
            && !half.first && matches!(half.lower.as_str(), "a" | "p")
            && dot.raw == "." && !dot.space)
        && next.raw.starts_with(char::is_lowercase)
        && (next.has("IN")
            || next.has("CC")
            || next.has("RB")
            || next.has("DT")
            // A determiner licenses the head of a time-modified noun
            // phrase across the final dot. Without it a following noun
            // can be the subject of a new sentence.
            || next.has("NN") && clock_determiner(before)
            || matches!(next.lower.as_str(), "every" | "each"))
    {
        return true;
    }
    if matches!(label.lower.as_str(), "fig" | "chap" | "sec" | "vol") {
        return super::number(next)
            || next.raw.len() == 1 && next.raw != "I" && next.raw.starts_with(char::is_uppercase);
    }
    let (count, unit) = label.lower.split_once('-').unwrap_or(("", &label.lower));
    matches!(unit, "oz" | "lb" | "ft")
        && next.raw.starts_with(char::is_lowercase)
        && next.has("NN")
        && if count.is_empty() {
            before.last().is_some_and(super::number)
        } else {
            count.bytes().all(|b| b.is_ascii_digit())
        }
}

fn clock_determiner(before: &[Token]) -> bool {
    let [prefix @ .., number, _, _] = before else {
        return false;
    };
    let determiner = match prefix {
        [.., det, hour, colon]
            if colon.raw == ":" && !colon.space && !number.space && super::number(hour) =>
        {
            det
        }
        [.., det] => det,
        _ => return false,
    };
    !determiner.last && (determiner.has("DT") || determiner.has("PRP$"))
}

// The surface forms "it" and "you" may be objects. Keep a possible
// adjective ("kept it dry") or direct object ("send you reports")
// available for context rules. Avoid crossing a boundary or treating
// the subject of an inverted auxiliary as an object.
pub(super) fn possible_complement(left: &[Token], word: &Token) -> bool {
    let [.., verb, pronoun] = left else {
        return false;
    };
    !pronoun.first
        && !word.first
        && verb.has("VB")
        && !verb
            .readings
            .iter()
            .any(|r| matches!(r.lemma.as_str(), "be" | "have") || r.lemma == "do" && r.pos != "VBG")
        && match pronoun.lower.as_str() {
            "it" => word.has("JJ") && !word.has("VBZ"),
            "you" => word.has("NNS") && word.has("VBZ"),
            _ => false,
        }
}

pub(super) fn counted_plural(tail: &[Token]) -> Option<usize> {
    for (i, token) in tail.iter().take(4).enumerate() {
        if token.first {
            break;
        }
        if token.has("NNS") {
            return Some(i);
        }
        if !token.has("JJ") {
            break;
        }
    }
    None
}

// A superlative immediately before a partitive "of" can itself be
// the head ("the tallest of the trees"), unlike "the tallest tree".
// Preserve the degree reading as well as the nominal one.
pub(super) fn partitive(word: &mut Token, tail: &[Token]) {
    let [of, determiner, rest @ ..] = tail else {
        return;
    };
    if of.first
        || of.lower != "of"
        || determiner.first
        || !(determiner.has("DT") || determiner.has("PRP$"))
        || counted_plural(rest).is_none()
    {
        return;
    }
    let mut readings = word.readings.clone();
    readings.push(Reading {
        lemma: word.lower.clone(),
        pos: "NN".into(),
    });
    word.set_readings(readings);
}

// Do not fold a name into the preceding preposition's dictionary
// noun sense. A capitalized adjective before a final common plural
// ("in Italian towns") is not a place followed by a singular verb.
pub(super) fn place_modifier(before: &Token, tail: &[Token]) -> bool {
    let [name, head, rest @ ..] = tail else {
        return false;
    };
    before.has("IN")
        && !name.first
        && name.raw.starts_with(char::is_uppercase)
        && name.has("NNP")
        && name.has("JJ")
        && !head.first
        && head.has("NNS")
        && !head.has("NNP")
        && (head.last
            || rest
                .first()
                .is_some_and(|t| matches!(t.raw, "." | "," | "!" | "?")))
}

// Distinguish a possessive NP governed by a preposition or a copula
// from contracted "is" and "has". Both the owner and the possessed
// head must be present in the same short phrase.
pub(super) fn possessive(prefix: &[Token], tail: &[Token]) -> bool {
    let Some((owner, left)) = prefix.split_last() else {
        return false;
    };
    if owner.first || !owner.has("NN") || owner.has("WP") {
        return false;
    }
    // Do not reach back to a previous clause or to a detached adjunct.
    let governed = left
        .last()
        .is_some_and(|w| matches!(w.lower.as_str(), "is" | "was" | "are" | "were"))
        || left
            .iter()
            .rev()
            .take(5)
            .take_while(|w| {
                !w.last
                    && !w.has("PCT")
                    // "for" also has a conjunction sense. Before a
                    // possessive pronoun it governs a nominal object.
                    && (!w.has("CC") || w.lower == "for" && owner.has("PRP"))
                    && (w.has("IN")
                        || w.has("DT")
                        || w.has("JJ")
                        || w.has("NNP")
                        || w.raw.contains('-')
                        || w.has("NN") && w.raw.starts_with(char::is_uppercase))
            })
            .any(|w| w.has("IN"));
    if !governed {
        return false;
    }
    for (i, w) in tail.iter().take(6).enumerate() {
        if w.first || w.has("PCT") || w.has("IN") || w.has("DT") || w.has("PRP") {
            break;
        }
        if w.has("NN") && !w.has("RB") && !w.has("VBG") && (!w.has("VBN") || w.has("NNP")) {
            return true;
        }
        if w.has("VBN") {
            return i == 0
                && owner.lower == "one"
                && tail.get(1).is_some_and(|n| !n.first && n.has("NN"));
        }
        if !(w.has("JJ") || w.has("RB") || w.has("CD") || i > 0 && w.has("CC")) {
            break;
        }
    }
    false
}

// Polite and comparative adverbs may intervene between the modal
// and its verb. Require an actual bare verb, not "you please her".
pub(super) fn modal_adverb(prefix: &[Token], word: &Token) -> bool {
    matches!(prefix, [.., modal, link] if !word.first && !link.first && modal.has("MD")
        && (link.has("PRP_S") && word.lower == "please"
            || link.lower == "as" && word.lower == "well"))
}

// Questions and inverted conditionals can put the subject between
// the modal and its bare infinitive. Require both a plural subject
// reading and a separate verb; "he should walks" stays an error.
pub(super) fn modal_subject(left: &[Token], noun: &Token, right: &[Token]) -> Option<usize> {
    let (modal, prefix) = left.split_last()?;
    if noun.first || !modal.has("MD") || !noun.has("NNS") || !noun.has("VBZ") {
        return None;
    }
    let question = modal.first
        || matches!(prefix, [.., wh, degree]
        if !degree.first && wh.has("WRB") && (degree.has("JJ") || degree.has("RB")));
    let conditional = modal.lower == "should"
        && matches!(prefix, [.., verb, object] if !object.first && object.has("PRP_O") && verb.has("VB"));
    if !question && !conditional {
        return None;
    }
    let next = right.first()?;
    let offset = usize::from(next.has("RB") && !next.has("VB"));
    let verb = right.get(offset)?;
    if next.first || verb.first || !verb.readings.iter().any(|r| r.pos == "VB") {
        return None;
    }
    // A proper name followed by a predicate ("Will likes music")
    // is not a modal question just because a noun also has a verb sense.
    if modal.has("NNP")
        && !right
            .iter()
            .take(12)
            .take_while(|w| !w.first)
            .any(|w| w.raw == "?")
    {
        return None;
    }
    Some(offset)
}

// A title-cased owner or full name after a preposition is not an
// infinitive, even when the given name has a dictionary verb sense.
pub(super) fn named_destination(t: &Token, right: &[Token]) -> bool {
    t.has("NNP")
        && t.raw.starts_with(char::is_uppercase)
        && matches!(right, [next, ..]
        if !next.first && next.space && next.raw.starts_with(char::is_uppercase)
        && (next.has("NNP") || next.readings.is_empty())
        && next.raw.chars().count() >= 3 && next.raw.chars().all(char::is_alphabetic))
}

// A numeric compound has one lexical head, unlike a range, version,
// subtraction or a typo after a number. Keep the latter tokens available
// for spelling and grammar checks. The caller confirms right adjacency.
pub(super) fn measure(before: &[Token], unit: &str, readings: &[Reading]) -> bool {
    let [prefix @ .., count, dash] = before else {
        return false;
    };
    if dash.raw != "-" || dash.space || !count.raw.bytes().all(|c| c.is_ascii_digit()) {
        return false;
    }
    if !count.space
        && (prefix.last().is_some_and(|p| p.raw == "-")
            || matches!(prefix, [.., dot, part, end]
            if dot.raw == "." && end.raw == "." && !end.space && !part.space && super::number(part)))
    {
        return false;
    }
    let capitals = unit.bytes().all(|c| c.is_ascii_uppercase());
    (capitals || unit.bytes().all(|c| c.is_ascii_lowercase() || c == b'-'))
        && readings.iter().any(|r| {
            matches!(r.pos.as_str(), "NN" | "NN:U" | "NN:UN")
                || capitals && r.pos == "NNP"
                || unit.contains('-') && r.pos == "JJ"
        })
}

// Productive compound modifiers often have no standalone dictionary
// entry. Admit them to a tentative NP, without inventing a POS tag, only
// with a separate common noun head in the same sentence.
pub(super) fn compound_modifier(ts: &[Token], start: usize, i: usize) -> bool {
    let t = &ts[i];
    if !t.readings.is_empty()
        || !t.raw.contains('-')
        || (!t.first && t.raw.starts_with(char::is_uppercase))
    {
        return false;
    }
    if t.raw.split_once('-').is_some_and(|(prefix, suffix)| {
        prefix.chars().all(char::is_alphabetic) && suffix.chars().all(char::is_uppercase)
    }) {
        // A coded identifier is not evidence for a regular adjective.
        return false;
    }
    let Some(head) = ts
        .get(i + 1)
        .filter(|n| !n.first && n.space && n.has("NN") && !n.has("NNP"))
    else {
        return false;
    };
    if i == start {
        t.first || ts[i - 1].has("IN") || ts[i - 1].has("PCT")
    } else {
        !matches!(ts[start].lower.as_str(), "a" | "an" | "this" | "that") || !head.has("NNS")
    }
}

// Decide whether to stop an existing NP; never infer a predicate from
// an ambiguous first noun directly after a determiner ("a can of tea").
pub(super) fn predicate(ts: &[Token], i: usize) -> bool {
    let t = &ts[i];
    let Some(n) = ts.get(i + 1).filter(|n| !n.first) else {
        return false;
    };
    if t.has("MD") {
        let main = if n.has("RB") {
            ts.get(i + 2).filter(|v| !v.first)
        } else {
            Some(n)
        };
        return main.is_some_and(|v| v.readings.iter().any(|r| r.pos == "VB"));
    }
    // Sentence-initial singular determiner + unambiguous common noun:
    // never infer a subject inside a preceding preposition's object. An
    // ambiguous plural/finite verb is a predicate before an adverb
    // or a terminal stop, not another part of the noun group.
    if t.has("VBZ")
        && t.has("NNS")
        && (n.has("RB") || matches!(n.raw, "." | "!" | "?"))
        && i >= 2
        && !ts[i - 1].first
        && ts[i - 2].first
        && matches!(ts[i - 2].lower.as_str(), "a" | "an" | "each")
        && ts[i - 1].has("NN")
        && ts[i - 1].readings.iter().all(|r| {
            matches!(r.pos.as_str(), "NN" | "NN:UN" | "NN:U")
                || r.pos == "JJ" && ts[i - 1].has("NN:UN") && n.has("PCT")
        })
    {
        return true;
    }
    // "A sound plan to ..." ends in a noun, despite the potential
    // present-tense reading of "plan". Require agreement with a plural
    // subject or a pronoun complement after the preposition.
    let plural = i > 0 && (ts[i - 1].has("NNS") || ts[i - 1].has("NNPS"));
    let to_object = ts.get(i + 2).is_some_and(|o| !o.first && o.has("PRP_O"));
    (t.has("VBD") && (n.has("PRP_O") || n.has("CD")))
        || (t.has("VBP") && n.has("TO") && (plural || to_object))
        || (n.has("VBN") && matches!(t.lower.as_str(), "have" | "has" | "had"))
}

fn nominal(modifiers: &[Token], head: &Token) -> Option<bool> {
    if head.has("VB:") || head.has("ADJ:") || !head.space {
        return None;
    }
    let mut plural = None;
    for reading in &head.readings {
        if !reading.pos.starts_with("NN:Inanim:") && !reading.pos.starts_with("NN:Anim:") {
            continue;
        }
        let mut fields = reading.pos.rsplit(':');
        let (Some(case), Some(number), Some(gender)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let feature = match number {
            "PL" => "PL",
            "Sin" => gender,
            _ => continue,
        };
        if modifiers.iter().all(|t| {
            t.readings.iter().any(|r| {
                let mut tag = r.pos.split(':');
                tag.next() == Some("ADJ")
                    && matches!(tag.next(), Some("Posit" | "MPR"))
                    && tag.next() == Some(feature)
                    && tag.next() == Some(case)
            })
        }) {
            if plural.is_some_and(|p| p != (number == "PL")) {
                return None;
            }
            plural = Some(number == "PL");
        }
    }
    plural
}

fn russian(ts: &mut [Token]) {
    let mut i = 0;
    while i < ts.len() {
        let n = ts[i..]
            .iter()
            .take(4)
            .take_while(|t| t.has("ADJ:Posit:") || t.has("ADJ:MPR:"))
            .count();
        if n == 0 || i + n == ts.len() {
            i += 1;
            continue;
        }
        if let Some(plural) = nominal(&ts[i..i + n], &ts[i + n]) {
            let (first, inside, end) = if plural {
                ("B-NP-plural", "I-NP-plural", "E-NP-plural")
            } else {
                ("B-NP-singular", "I-NP-singular", "E-NP-singular")
            };
            ts[i].chunks.push(first);
            for t in &mut ts[i + 1..=i + n] {
                t.chunks.push(inside);
            }
            ts[i + n].chunks.push(end);
            i += n + 1;
        } else {
            i += 1;
        }
    }
}

fn english(ts: &mut [Token]) {
    // Mark a subordinate clause with coordinated subjects. A bare "that"
    // can also be a determiner: require both subjects and a finite predicate.
    for i in 0..ts.len() {
        if matches!(ts[i].lower.as_str(), "that" | "as" | "whether") {
            let start =
                i + 1 + usize::from(ts.get(i + 1).is_some_and(|t| t.has("RB") && !t.has("PRP")));
            if let Some([left, link, right, finite, ..]) = ts.get(start..) {
                if (left.has("PRP_S") || left.has("NNP"))
                    && matches!(link.lower.as_str(), "and" | "or")
                    && right.has("PRP_S")
                    && (finite.has("MD")
                        || finite.has("VBP")
                        || finite.has("VBZ")
                        || finite.has("VBD"))
                {
                    ts[i].chunks.push("B-SBAR");
                }
            }
        }
        // The shared head determines the number of the outer group.
        if matches!(ts[i].lower.as_str(), "many" | "several" | "few" | "various") {
            if let Some(n) = super::nominals::coordinated(&ts[i + 1..]) {
                for (j, t) in ts[i..=i + n].iter_mut().enumerate() {
                    let tag = if j == 0 {
                        "B-NP-plural"
                    } else if j == n {
                        "E-NP-plural"
                    } else {
                        "I-NP-plural"
                    };
                    if !t.chunks.contains(&tag) {
                        t.chunks.push(tag);
                    }
                }
            }
        }
    }
    // A pair of coordinated verbs shares a single subject. Keep
    // the old tags for queries about the individual lexical parts.
    for i in 3..ts.len() {
        if ts[i - 3].has("PRP_S")
            && ts[i - 2].has("VBP")
            && ts[i - 2].chunks.contains(&"B-VP")
            && ts[i - 1].has("CC")
            && matches!(ts[i - 1].lower.as_str(), "and" | "or")
            && ts[i].has("VBP")
            && ts[i - 2].readings.iter().all(|r| r.pos.starts_with("VB"))
        {
            for token in &mut ts[i - 1..=i] {
                if !token.chunks.contains(&"I-VP") {
                    token.chunks.push("I-VP");
                }
            }
        }
    }
    // A modal and a bare verb form a chain, but an ambiguous modal
    // (also a noun) is not itself the lexical head. Keep the beginning
    // of the nested bare VP visible alongside the outer continuation.
    for i in 1..ts.len() {
        if ts[i - 1].has("MD")
            && ts[i - 1].has("NN")
            && ts[i - 1].chunks.contains(&"B-VP")
            && ts[i].chunks.contains(&"I-VP")
            && ts[i].readings.iter().any(|r| r.pos == "VB")
        {
            ts[i].chunks.push("B-VP");
        }
    }
    // A separated perfect tense is one verb group. Do not attach an
    // object or a following, independently finite verb to this group.
    for i in 2..ts.len() {
        if matches!(ts[i - 2].lower.as_str(), "have" | "has" | "had")
            && ts[i - 2]
                .chunks
                .iter()
                .any(|c| matches!(*c, "B-VP" | "I-VP"))
            && ts[i - 1].chunks.contains(&"B-ADVP")
            && ts[i].chunks.contains(&"B-VP")
            && ts[i].has("VBN")
            && ts[i].readings.iter().all(|r| r.pos == "VBN")
        {
            ts[i - 1].chunks.push("I-VP");
            ts[i].chunks.retain(|c| *c != "B-VP");
            ts[i].chunks.push("I-VP");
        }
    }
}

pub(super) fn annotate(tokens: &mut [Token], lang: Language) {
    for ts in tokens.split_inclusive_mut(|t| t.last) {
        match lang {
            Language::Russian => russian(ts),
            Language::English => english(ts),
            Language::Text => return,
        }
    }
}
