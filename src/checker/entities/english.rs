//! Local English frames which require more than title case. Neither the
//! neighbour's POS nor a spelling exception is propagated to other mentions.
use super::{name_anchor, name_case, near, predicate, spaced, title_before, Lexicon, Token};
use crate::Speller;

pub(super) fn split(word: &str, proposal: &str) -> bool {
    proposal.split_once(' ').is_some_and(|(a, b)| {
        a.chars().count() >= 2 && b.chars().count() >= 2 && word.strip_prefix(a) == Some(b)
    })
}

// A Roman ordinal alone can be a product code. Require a nominal frame
// or a predicate; distinguish "I" as a pronoun before an ordinary verb.
pub(super) fn regnal(text: &str, ts: &[Token], i: usize) -> bool {
    let Some(number) = ts.get(i + 1) else {
        return false;
    };
    if !matches!(
        number.raw,
        "I" | "II"
            | "III"
            | "IV"
            | "V"
            | "VI"
            | "VII"
            | "VIII"
            | "IX"
            | "X"
            | "XI"
            | "XII"
            | "XIII"
            | "XIV"
            | "XV"
            | "XVI"
            | "XVII"
            | "XVIII"
            | "XIX"
            | "XX"
    ) || !spaced(text, &ts[i..=i + 1])
    {
        return false;
    }
    let prev = i
        .checked_sub(1)
        .filter(|&p| spaced(text, &ts[p..=i]))
        .map(|p| &ts[p]);
    let next = ts.get(i + 2).filter(|_| spaced(text, &ts[i + 1..=i + 2]));
    if number.raw == "I" {
        return prev.is_some_and(|p| p.has("VB") || p.raw == "of")
            && (number.last || next.is_some_and(|n| matches!(n.raw, "(" | "of" | "with")));
    }
    prev.is_some_and(|p| {
        matches!(
            p.raw,
            "of" | "king" | "queen" | "emperor" | "empress" | "pharaoh"
        )
    }) || next.is_some_and(predicate)
}

fn parts(word: &str) -> Option<(&str, &str)> {
    let (a, b) = word.split_once(['-', '‐', '‑'])?;
    (a != b
        && [a, b]
            .iter()
            .all(|s| (4..=40).contains(&s.chars().count()) && name_case(s, false)))
    .then_some((a, b))
}

pub(super) fn accented_given(text: &str, ts: &[Token], i: usize) -> bool {
    !ts[i].raw.is_ascii()
        && ts.get(i + 1).is_some_and(|n| parts(n.raw).is_some())
        && (i > 0
            && spaced(text, &ts[i - 1..=i + 1])
            && (ts[i - 1].has("IN") || ts[i - 1].has("TO") || ts[i - 1].has("VB"))
            || ts.get(i + 2).is_some_and(predicate) && spaced(text, &ts[i..=i + 2]))
}

pub(in crate::checker) struct Surname<'a> {
    pub(in crate::checker) stem: &'a str,
    strong: bool,
}

pub(in crate::checker) fn surname<'a>(
    text: &str,
    ts: &[Token<'a>],
    i: usize,
    lex: &Lexicon,
    speller: &Speller,
) -> Option<Surname<'a>> {
    let (a, b) = parts(ts[i].raw)?;
    let prev = i
        .checked_sub(1)
        .filter(|&p| spaced(text, &ts[p..=i]))
        .map(|p| &ts[p]);
    let given = prev.is_some_and(|p| name_anchor(p, false) || title_before(p, None, false));
    let accented = prev.is_some_and(|p| {
        !p.raw.is_ascii()
            && name_case(p.raw, false)
            && p.raw.chars().count() >= 4
            && (given || accented_given(text, ts, i - 1))
    });
    let personal = (ts[i].first || prev.is_some_and(|p| p.raw == ","))
        && ts
            .get(i + 2)
            .is_some_and(|n| matches!(n.raw, "me" | "us" | "him" | "her" | "them" | "you"))
        && ts[i + 1].has("VBD")
        && spaced(text, &ts[i..=i + 2]);
    let strong = accented || personal;
    if !(given || strong)
        || speller.forbidden(ts[i].raw)
        || speller.forbidden(a)
        || speller.forbidden(b)
    {
        return None;
    }
    let (known, stem) = match (speller.accepts(a), speller.accepts(b)) {
        (true, false) => (a, b),
        (false, true) => (b, a),
        _ => return None,
    };
    // An NNP reading may coexist with a verb, adjective or mass noun.
    // Only singular count nouns can double as surnames here. Without a
    // proper-name reading (e.g. units), require the stronger frame too.
    let rs = lex.analyze(known);
    if rs.is_empty()
        || !rs.iter().all(|r| matches!(r.pos.as_str(), "NN" | "NNP"))
        || !strong && !rs.iter().any(|r| r.pos == "NNP")
        || !lex.analyze(stem).is_empty()
    {
        return None;
    }
    Some(Surname { stem, strong })
}

impl Surname<'_> {
    pub(in crate::checker) fn permits(&self, lex: &Lexicon, choices: &[String]) -> bool {
        let lower: Vec<_> = self.stem.chars().flat_map(char::to_lowercase).collect();
        choices.iter().all(|s| {
            if !near(&lower, s) {
                return true;
            }
            // In a strong personal frame a different proper name with
            // one interior vowel changed is inconclusive. Never disregard
            // a doubled, omitted or transposed letter.
            if !self.strong || lower.len() < 6 || s.chars().count() != lower.len() {
                return false;
            }
            let mut edits = lower
                .iter()
                .copied()
                .zip(s.chars().flat_map(char::to_lowercase))
                .enumerate()
                .filter(|(_, (x, y))| x != y);
            let vowel = |c| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u');
            edits
                .next()
                .is_some_and(|(j, (x, y))| j > 0 && j + 1 < lower.len() && vowel(x) && vowel(y))
                && edits.next().is_none()
                && lex.analyze(s).iter().any(|r| r.pos == "NNP")
        })
    }
}
