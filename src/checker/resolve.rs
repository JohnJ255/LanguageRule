//! Resolve overlap before projecting offsets to UTF-16. A weak hint that
//! starts earlier must not erase a specific repair inside it.
use super::{Finding, Language};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashSet},
};

#[derive(Ord, PartialOrd, PartialEq, Eq, Clone, Copy)]
enum Tier {
    Repetition,
    Clause,
    Specific,
    Context,
    Broad,
    Guess,
    Initial,
    Dictionary,
    Casing,
    Style,
}

fn tier(lang: Language, finding: &Finding) -> Tier {
    let id = finding.rule.id.as_str();
    match (lang, id) {
        (Language::Text, _) => Tier::Specific,
        // Russian adjacent predicates can be misread as a list. English
        // has dedicated punctuation rules for repeated intensifiers.
        (Language::Russian, "WORD_REPEAT_RULE") => Tier::Repetition,
        (Language::Russian, "LR_RU_CLAUSE_COMMA") => Tier::Clause,
        (_, "AllCaps") => Tier::Casing,
        (_, "LR_REPEATED_SENTENCE") => Tier::Style,
        (_, "UPPERCASE_SENTENCE_START") => Tier::Initial,
        (_, id) if id.starts_with("MORFOLOGIK_RULE_") => Tier::Dictionary,
        (Language::English, id) if id.starts_with("EN_MULTITOKEN_SPELLING_") => Tier::Guess,
        // Broad part-of-speech warnings. More precise XML patterns can
        // diagnose the missing word or supply a lexical replacement.
        (Language::English, "PRONOUN_NOUN" | "A_INFINITIVE" | "WANT_TO_NN" | "ARE_WE_HAVE") => {
            Tier::Broad
        }
        (Language::English, "PRP_JJ" | "PRP_THE" | "PRP_MD_NN" | "PRP_RB_NO_VB") => Tier::Context,
        (Language::Russian, "DoubleNOT") => Tier::Broad,
        // Independent fallback checks do not override specific imported
        // rules for the same grammatical construction.
        (_, id) if id.starts_with("LR_FALLBACK_") => Tier::Context,
        _ => Tier::Specific,
    }
}

// Canonical edit, independent of how much unchanged context a rule
// includes in its marker. Strip the suffix first so an insertion before
// a space is not instead interpreted as an insertion after that space.
fn edit<'a>(text: &str, f: &Finding, replacement: &'a str) -> (usize, usize, &'a str) {
    let source = &text[f.span.clone()];
    let suffix = source
        .chars()
        .rev()
        .zip(replacement.chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum::<usize>();
    let source = &source[..source.len() - suffix];
    let replacement = &replacement[..replacement.len() - suffix];
    let prefix = source
        .chars()
        .zip(replacement.chars())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum::<usize>();
    (
        f.span.start + prefix,
        f.span.end - suffix,
        &replacement[prefix..],
    )
}

// Equal spans have only one visible message. Conserve a compatible
// alternative without turning every competing rule (notably spelling)
// into a source of recommendations. The primary correction stays first.
fn combine(lang: Language, primary: &mut Finding, other: &mut Finding) {
    if primary.replacements.is_empty() || other.replacements.is_empty() {
        return;
    }
    // Better chunk boundaries can make the generic cardinal rule fire
    // alongside the more constrained pack rule. Preserve the pack ID
    // only for identical ordered repairs, never hide a different choice.
    if lang == Language::English
        && primary.rule.id == "CD_NN"
        && other.rule.id == "LR_EN_COUNT_NOUN"
        && primary
            .replacements
            .iter()
            .map(|r| &r.value)
            .eq(other.replacements.iter().map(|r| &r.value))
    {
        std::mem::swap(primary, other);
        return;
    }
    let ids = (primary.rule.id.as_str(), other.rule.id.as_str());
    let same_first = primary.replacements[0].value == other.replacements[0].value;
    let compatible = same_first && ids.0 == ids.1 && primary.message == other.message
        || lang == Language::English
            && (matches!(ids, ("WILL_BASED_ON", "MD_BASEFORM"))
                || same_first
                    && matches!(
                        ids,
                        ("IT_IS", "IT_IS_2")
                            | ("IT_IS_2", "IT_IS")
                            | ("PRP_HAVE_VB", "HAVE_PART_AGREEMENT")
                            | ("HAVE_PART_AGREEMENT", "PRP_HAVE_VB")
                    ));
    if compatible {
        for suggestion in other.replacements.drain(..) {
            if primary.replacements.len() >= 20 {
                break;
            }
            if !primary
                .replacements
                .iter()
                .any(|r| r.value == suggestion.value)
            {
                primary.replacements.push(suggestion);
            }
        }
    }
}

pub(super) fn resolve(
    lang: Language,
    text: &str,
    mut candidates: Vec<Finding>,
) -> impl Iterator<Item = Finding> {
    for f in &mut candidates {
        let original = &text[f.span.clone()];
        let mut seen = HashSet::new();
        f.replacements
            .retain(|r| r.value != original && seen.insert(r.value.clone()));
    }
    // On the very same characters a contextual suggestion can be as
    // useful as a narrow one (e.g. an uncontracted form of "be"). In
    // that case keep XML order rather than discarding its alternatives.
    candidates.sort_by_cached_key(|f| {
        let rank = match tier(lang, f) {
            Tier::Context if !f.replacements.is_empty() => Tier::Specific,
            other => other,
        };
        (
            f.span.start,
            Reverse(f.span.end),
            rank,
            // A dedicated lexical confusion can offer both a corrected
            // auxiliary and an inflected verb. Preserve those choices
            // before a generic conjugation of the misspelled auxiliary.
            lang == Language::English && f.rule.id != "DOSE_DOES",
            // At the same span, prefer the question-specific diagnosis
            // over a generic duplicate auxiliary (also used in statements).
            lang == Language::English && f.rule.id == "DO_XX_MD_VB",
            lang == Language::Russian && f.rule.id.starts_with("Unify_"),
            !f.replacements.iter().any(|r| r.value.contains(", ")),
        )
    });
    candidates.dedup_by(|other, primary| {
        if primary.span != other.span {
            return false;
        }
        combine(lang, primary, other);
        true
    });
    // Preserve the existing range/ID if another rule merely chooses a
    // smaller marker for the exact same set of edits. Transfer the best
    // priority to this representative before resolving real conflicts.
    let mut ranks: Vec<_> = candidates.iter().map(|f| Some(tier(lang, f))).collect();
    let mut repairs = std::collections::HashMap::<Vec<_>, usize>::new();
    let mut previous_end = 0;
    for (i, f) in candidates.iter().enumerate() {
        let overlaps = f.span.start < previous_end
            || candidates
                .get(i + 1)
                .is_some_and(|next| next.span.start < f.span.end);
        previous_end = previous_end.max(f.span.end);
        if !overlaps || f.replacements.is_empty() {
            continue;
        }
        let mut edits: Vec<_> = f
            .replacements
            .iter()
            .map(|r| edit(text, f, &r.value))
            .collect();
        edits.sort_unstable();
        let winner = repairs.entry(edits).or_insert(i);
        if *winner != i {
            let mut loser = i;
            // A standalone pronoun after a quantifier is not a singular
            // noun needing an inflection. Keep the pronoun's own marker
            // only if both rules propose exactly the same edits.
            if lang == Language::English
                && candidates[*winner].rule.id == "MANY_NN"
                && f.rule.id == "SEVERAL_OTHER"
            {
                std::mem::swap(winner, &mut loser);
            }
            ranks[*winner] = ranks[*winner].min(ranks[loser]);
            ranks[loser] = None;
        }
    }
    drop(repairs);
    // Resolve different ranges by priority before source position.
    let mut ordered: Vec<_> = ranks
        .into_iter()
        .zip(candidates)
        .filter_map(|(rank, f)| rank.map(|rank| (rank, f)))
        .collect();
    ordered.sort_by_key(|(rank, _)| *rank);
    let mut accepted = BTreeMap::<usize, Finding>::new();
    for (_, f) in ordered {
        // Accepted ranges are disjoint, so the predecessor of the end
        // is the only interval we need to test for intersection.
        if let Some((_, prev)) = accepted.range(..f.span.end).next_back() {
            if prev.span.end > f.span.start {
                continue;
            }
        }
        accepted.insert(f.span.start, f);
    }
    accepted.into_values()
}

#[test]
fn same_span_keeps_alternatives_but_not_incompatible_diagnoses() {
    let hit = |id, values: &[&str]| {
        Finding::new(
            0..6,
            id,
            "X",
            "X",
            "X",
            values.iter().map(|s| s.to_string()).collect(),
        )
    };
    let selected = resolve(
        Language::English,
        "called",
        vec![
            hit("WILL_BASED_ON", &["be called"]),
            hit("MD_BASEFORM", &["call"]),
            hit("MORFOLOGIK_RULE_EN_US", &["caller"]),
            hit("WILL_BASED_ON", &["be called", "be called"]),
        ],
    )
    .next()
    .unwrap();
    assert_eq!(selected.rule.id, "WILL_BASED_ON");
    assert_eq!(
        selected
            .replacements
            .iter()
            .map(|r| r.value.as_str())
            .collect::<Vec<_>>(),
        ["be called", "call"]
    );
}

#[test]
fn equivalent_edits_retain_context_even_when_the_narrower_rule_has_priority() {
    let source = "🙂 We ready";
    let hit = |end, id, values: &[&str]| {
        Finding::new(
            5..end,
            id,
            "X",
            "X",
            "X",
            values.iter().map(|s| s.to_string()).collect(),
        )
    };
    let long = || hit(source.len(), "PRP_JJ", &["We are ready", "We were ready"]);
    let short = hit(7, "NARROW", &["We were", "We are"]);
    let selected = resolve(Language::English, source, vec![short, long()])
        .next()
        .unwrap();
    assert_eq!(selected.span, 5..source.len());
    let different = hit(7, "NARROW", &["We might be"]);
    let selected = resolve(Language::English, source, vec![long(), different])
        .next()
        .unwrap();
    assert_eq!(selected.span, 5..7);
}

#[test]
fn disjoint_repairs_survive_nested_and_crossing_hints() {
    let hit = |a, b, id| Finding::new(a..b, id, "X", "X", "X", vec!["x".into(), "x".into()]);
    let input = vec![
        hit(0, 10, "PRONOUN_NOUN"),
        hit(2, 8, "PRP_JJ"),
        hit(7, 10, "B"),
        hit(0, 2, "C"),
        hit(3, 6, "A"),
        hit(4, 7, "D"),
        hit(6, 7, "E"),
    ];
    let found = resolve(Language::English, "abcdefghij", input).collect::<Vec<_>>();
    assert_eq!(
        found.iter().map(|f| f.rule.id.as_str()).collect::<Vec<_>>(),
        ["C", "A", "E", "B"]
    );
    assert!(found.iter().all(|f| f.replacements.len() == 1));
    let equal = vec![hit(0, 3, "PRP_JJ"), hit(0, 3, "NARROW")];
    assert_eq!(
        resolve(Language::English, "abc", equal)
            .next()
            .unwrap()
            .rule
            .id,
        "PRP_JJ"
    );
}
