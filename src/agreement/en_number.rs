//! Singular subjects in English declaratives. Do not transfer the number
//! of a nearby complement to the subject or choose a noun as the verb.
use super::{emit, exact, unique, Finding, Lexicon, Token};

pub(super) fn present(verb: &Token, lex: &Lexicon, out: &mut Vec<Finding>) {
    // An uninflected form before a noun may be a compound modifier.
    // Avoid modals, auxiliaries, noun/verb homonyms and invariant forms.
    if !verb.raw.starts_with(char::is_lowercase)
        || !exact(verb, "VBP")
        || !verb
            .original_readings()
            .iter()
            .all(|r| matches!(r.pos.as_str(), "VB" | "VBP"))
        || matches!(
            verb.lower.as_str(),
            "be" | "do" | "have" | "need" | "dare" | "let"
        )
    {
        return;
    }
    let Some(lemma) = unique(
        verb.readings
            .iter()
            .filter(|r| r.pos == "VBP")
            .map(|r| r.lemma.clone()),
    ) else {
        return;
    };
    let forms = lex
        .generate(&lemma, |tag| tag == "VBZ")
        .into_iter()
        .filter(|form| {
            lex.analyze(form)
                .iter()
                .any(|r| r.pos == "VBZ" && r.lemma == lemma)
        });
    if let Some(form) = unique(forms) {
        emit(out, verb, "LR_FALLBACK_EN_PRESENT_NUMBER", false,
            "A singular subject normally takes the third-person singular form in the present tense.", form);
    }
}

pub(super) fn partitive(ts: &[Token], out: &mut Vec<Finding>) {
    // Require the quantified subject at the start of the sentence. In
    // "if one of them were..." and "one of those who were..." the plural
    // spelling can be correct for different reasons.
    let [one, of, tail @ ..] = ts else {
        return;
    };
    if !matches!(one.lower.as_str(), "one" | "each") || of.lower != "of" || !of.has("IN") {
        return;
    }
    let rest = match tail {
        [pronoun, rest @ ..]
            if pronoun.has("PRP_O") && matches!(pronoun.lower.as_str(), "us" | "you" | "them") =>
        {
            rest
        }
        [det, words @ ..]
            if det.has("PRP$") || matches!(det.lower.as_str(), "the" | "these" | "those") =>
        {
            let Some(i) = words
                .iter()
                .take(3)
                .position(|t| exact(t, "NNS") || exact(t, "NNPS"))
            else {
                return;
            };
            if !words[..i].iter().all(|t| t.has("JJ") || t.has("CD")) {
                return;
            }
            &words[i + 1..]
        }
        _ => return,
    };
    let [verb, complement, ..] = rest else {
        return;
    };
    if complement.has("PCT") || complement.has("WP") {
        return;
    }
    let replacement = match verb.lower.as_str() {
        "are" => "is",
        "were" => "was",
        "have" if complement.has("VBN") => "has",
        _ => return,
    };
    emit(
        out,
        verb,
        "LR_FALLBACK_EN_PARTITIVE",
        false,
        "The subject is singular; the plural noun or pronoun belongs to the “of” phrase.",
        replacement.into(),
    );
}
