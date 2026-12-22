//! Past tense / participle homographs that can escape the XML check.
//! Keep dictionary readings intact: they are also used in other registers.
use super::{emit, unique, Finding, Lexicon, Token};

const ID: &str = "HAVE_PART_AGREEMENT";

fn participle(verb: &Token, lex: &Lexicon) -> Option<String> {
    // Some dictionaries attach both VBD and VBN to the same spelling.
    // A different VBN is NOT sufficient evidence in general (got/gotten).
    // Limit this to a small class with three distinct standard forms.
    let lemma = unique(
        verb.original_readings()
            .iter()
            .filter(|r| r.pos == "VBD")
            .map(|r| r.lemma.clone()),
    )?;
    if !matches!(lemma.as_str(), "begin" | "drink" | "ring" | "sing" | "swim") {
        return None;
    }
    let (stem, ending) = lemma.rsplit_once('i')?;
    let grade = |word: &str, vowel: &str| {
        word.strip_prefix(stem).and_then(|w| w.strip_suffix(ending)) == Some(vowel)
    };
    if !grade(&verb.lower, "a") {
        return None;
    }
    // The spelling is generated, not produced by editing the input.
    // Verify that it really is a participle of this particular lemma.
    unique(
        lex.generate(&lemma, |tag| tag == "VBN")
            .into_iter()
            .filter(|form| {
                grade(form, "u")
                    && lex
                        .analyze(form)
                        .iter()
                        .any(|r| r.lemma == lemma && r.pos == "VBN")
            }),
    )
}

fn clause_start(prefix: &[Token]) -> bool {
    match prefix {
        [] => true,
        [.., before]
            if matches!(
                before.lower.as_str(),
                "," | ";"
                    | ":"
                    | "—"
                    | "“"
                    | "\""
                    | "‘"
                    | "and"
                    | "but"
                    | "or"
                    | "if"
                    | "when"
                    | "while"
                    | "since"
                    | "before"
                    | "after"
                    | "because"
            ) =>
        {
            true
        }
        [.., prep, time]
            if matches!(
                prep.lower.as_str(),
                "by" | "before" | "after" | "at" | "since" | "until"
            ) && matches!(
                time.lower.as_str(),
                "dawn"
                    | "sunrise"
                    | "noon"
                    | "midday"
                    | "sunset"
                    | "dusk"
                    | "nightfall"
                    | "midnight"
                    | "breakfast"
                    | "lunch"
                    | "dinner"
            ) =>
        {
            true
        }
        _ => false,
    }
}

fn subject(prefix: &[Token], aux: &Token) -> bool {
    let Some((head, before)) = prefix.split_last() else {
        return false;
    };
    let third = if head.has("PRP_S") {
        // Exclude zero relatives: in "the horse we had drank milk",
        // "had" is possessive and "drank" begins the main predicate.
        if !clause_start(before) {
            return false;
        }
        matches!(head.lower.as_str(), "he" | "she" | "it")
    } else {
        let singular = head.chunks.contains(&"E-NP-singular");
        if !head.has("NN") || !(singular || head.chunks.contains(&"E-NP-plural")) {
            return false;
        }
        let Some(offset) = prefix
            .iter()
            .rev()
            .take(4)
            .position(|t| t.chunks.iter().any(|tag| tag.starts_with("B-NP-")))
        else {
            return false;
        };
        if !clause_start(&before[..before.len() - offset]) {
            return false;
        }
        singular
    };
    aux.lower == "had" || (aux.lower == "has") == third
}

// "have live here for years": the time adjunct constrains a finite
// perfect, unlike "have live music here" or possessive "have work".
fn duration(verb: &Token, tail: &[Token], lex: &Lexicon) -> Option<String> {
    if verb
        .original_readings()
        .iter()
        .any(|r| r.pos.starts_with("NN") || r.pos == "VBN")
        || !verb.raw.chars().all(char::is_lowercase)
    {
        return None;
    }
    let [place, prep, rest @ ..] = tail else {
        return None;
    };
    if !matches!(
        place.lower.as_str(),
        "here" | "there" | "abroad" | "together"
    ) || !matches!(prep.lower.as_str(), "since" | "for")
        || rest.len() < 2
    {
        return None;
    }
    let lemma = unique(
        verb.original_readings()
            .iter()
            .filter(|r| r.pos == "VB")
            .map(|r| r.lemma.clone()),
    )?;
    unique(
        lex.generate(&lemma, |tag| tag == "VBN")
            .into_iter()
            .filter(|word| {
                lex.analyze(word)
                    .iter()
                    .any(|r| r.lemma == lemma && r.pos == "VBN")
            }),
    )
}

pub(super) fn check(ts: &[Token], lex: &Lexicon, out: &mut Vec<Finding>) {
    for (index, aux) in ts.iter().enumerate() {
        if !matches!(aux.lower.as_str(), "has" | "had" | "have" | "'ve")
            || !aux
                .readings
                .iter()
                .any(|r| r.lemma == "have" && r.pos.starts_with("VB"))
        {
            continue;
        }
        let mut rest = &ts[index + 1..];
        if clause_start(&ts[..index])
            && matches!(rest, [pronoun, ..] if pronoun.has("PRP_S"))
            && rest.last().is_some_and(|t| t.raw == "?")
        {
            rest = &rest[1..];
        } else if !subject(&ts[..index], aux) {
            continue;
        }
        for _ in 0..2 {
            match rest {
                [adv, tail @ ..]
                    if adv.has("RB")
                        && matches!(
                            adv.lower.as_str(),
                            "not"
                                | "n't"
                                | "already"
                                | "almost"
                                | "never"
                                | "ever"
                                | "just"
                                | "really"
                                | "often"
                                | "recently"
                                | "only"
                                | "finally"
                        ) =>
                {
                    rest = tail
                }
                _ => break,
            }
        }
        let [verb, tail @ ..] = rest else {
            continue;
        };
        if let Some(form) = duration(verb, tail, lex) {
            if !out
                .iter()
                .any(|f| f.span.start < verb.end && f.span.end > verb.start)
            {
                emit(
                    out,
                    verb,
                    ID,
                    false,
                    "Use a past participle after the auxiliary “have”.",
                    form,
                );
            }
            continue;
        }
        // Context selects the expected participle, not necessarily a
        // standard spelling. The dictionary also tags some past forms
        // as VBN, so inspect the original VBD evidence and noun guard.
        if !verb.has("VBD") && !verb.has("VBN")
            || !verb.raw.starts_with(char::is_lowercase)
            || verb
                .original_readings()
                .iter()
                .any(|r| r.pos.starts_with("NN"))
                && !tail
                    .first()
                    .is_some_and(|t| t.has("DT") || t.has("PRP$") || t.has("PRP_O"))
        {
            continue;
        }
        if let Some(form) = participle(verb, lex) {
            // An existing XML warning may offer several valid alternatives.
            if out
                .iter()
                .any(|f| f.span.start < verb.end && f.span.end > verb.start)
            {
                continue;
            }
            emit(
                out,
                verb,
                ID,
                false,
                "In standard English, consider the past participle after the auxiliary “have”.",
                form,
            );
        }
    }
}
