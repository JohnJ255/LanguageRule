//! Request-local negative index for the immutable grammar pass. A failed
//! mandatory first part costs exactly one step of Pattern::extend. Only
//! that failure is reusable: the tail always sees the actual position.
use super::{Part, Pattern, Predicate, Result, Test, Token};
use std::{borrow::Cow, collections::HashMap};

mod finite;

// Dense leading POS tests are common in English. The ordinary lexical
// index is intentionally conservative and falls back to a full scan on
// dense matches. Here the key includes *all* observable fields for this
// restricted class of tests, so positive as well as negative results can
// be shared. Never use this index during mutable disambiguation.
#[derive(Default)]
pub(super) struct PosIndex {
    classes: Vec<(usize, bool)>,
    slots: Vec<usize>,
    hits: Vec<usize>,
}

impl PosIndex {
    pub(super) fn starts(
        &mut self,
        pattern: &Pattern,
        ts: &[Token],
        budget: &mut usize,
    ) -> Result<Option<&[usize]>> {
        let first = &pattern.parts[0];
        let [p] = first.tests.as_slice() else {
            return Ok(None);
        };
        if ts.len() < 48
            || first.min == 0
            || first.max == 0
            || pattern.raw
            || !matches!(p.word, Test::Any)
            || !matches!(p.tag, Test::Regex(_))
            || !matches!(p.chunk, Test::Any)
            || p.reference.is_some()
            || p.lexical_context
            || !p.exceptions.is_empty()
        {
            return Ok(None);
        }
        if self.slots.is_empty() {
            let mut lookup = HashMap::new();
            for (i, t) in ts.iter().enumerate() {
                let tags: Vec<_> = t.readings.iter().map(|r| r.pos.as_str()).collect();
                let key = (tags, t.raw.is_empty(), t.last, t.space);
                let slot = lookup.entry(key).or_insert_with(|| {
                    self.classes.push((i, false));
                    self.classes.len() - 1
                });
                self.slots.push(*slot);
            }
        }
        if self.classes.len() * 2 > ts.len() {
            return Ok(None);
        }
        for (i, accepted) in &mut self.classes {
            *accepted = first.accepts(ts, *i, &[], false);
        }
        self.hits.clear();
        self.hits.extend(
            self.slots
                .iter()
                .enumerate()
                .filter_map(|(i, &slot)| self.classes[slot].1.then_some(i)),
        );
        // A failed mandatory first test spends exactly one step.
        *budget = budget
            .checked_sub(ts.len() - self.hits.len())
            .ok_or("pattern work limit")?;
        Ok(Some(&self.hits))
    }
}

#[derive(Default)]
pub(super) struct Starts<'a> {
    groups: Vec<Vec<usize>>,
    candidates: Vec<usize>,
    heads: HashMap<u8, Vec<usize>>,
    forms: HashMap<Cow<'a, str>, Vec<usize>>,
    other_folds: Vec<usize>,
    tags: HashMap<&'a str, Vec<usize>>,
}

fn local(p: &Predicate) -> bool {
    p.reference.is_none()
        && p.exceptions
            .iter()
            .all(|(delta, guard)| *delta == 0 && local(guard))
}

// Lowercasing and regex simple case folding agree on these two alphabets.
// A character outside them may still match (e.g. ſ in the *middle* of a
// word). Keep its position unconditionally for the actual regex to decide.
fn basic(c: char) -> bool {
    c.is_ascii() || matches!(c, 'А'..='я' | 'ё' | 'Ё')
}

fn folded(s: &str) -> Cow<'_, str> {
    if s.is_ascii() && !s.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Borrowed(s)
    } else {
        Cow::Owned(s.to_lowercase())
    }
}

// Only a complete disjunction of literal strings. No anchors, classes,
// empty arms, escaping, grouping or metacharacters other than the separator.
fn alternatives(re: &str) -> Option<&str> {
    let body = re.strip_prefix(r"\A(?:")?.strip_suffix(r")\z")?;
    (body.len() <= 256
        && body.split('|').all(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| basic(c) && (c.is_alphanumeric() || matches!(c, '-' | '_' | '\'')))
        }))
    .then_some(body)
}

// Compile once, not on every document. Keeping a single string avoids an
// allocation per word in the persistent rule set. The expansion grammar
// never emits a literal '|'. Preserve the ordinary linear fallback for
// unsupported regexes, negation, optional starts and alternate first tests.
pub(super) fn keys(first: &Part) -> Option<Box<str>> {
    let p = first.tests.first()?;
    if first.min == 0 || (!first.all && first.tests.len() != 1) || p.negate || p.reference.is_some()
    {
        return None;
    }
    let Test::Regex(re) = &p.word else {
        return None;
    };
    if let Some(words) = alternatives(re.as_str()) {
        return Some(words.to_lowercase().into_boxed_str());
    }
    finite::expand(re.as_str())
}

// A conservative necessary condition, never a replacement for the regex.
// Look only at leading ASCII letters, keep non-ASCII initials (including
// Unicode simple folds such as the Kelvin sign), and decline nested choices.
fn initials(test: &Test) -> Option<u32> {
    let letter = |s: &str| {
        let first = s.as_bytes().first()?.to_ascii_lowercase();
        first.is_ascii_lowercase().then(|| 1u32 << (first - b'a'))
    };
    match test {
        Test::Literal(s, _) => letter(s),
        Test::Regex(re) => {
            let body = re.as_str().strip_prefix(r"\A(?:")?.strip_suffix(r")\z")?;
            if !body.contains('|') {
                if matches!(body.as_bytes().get(1), Some(b'?' | b'*' | b'{')) {
                    return None;
                }
                return letter(body);
            }
            if !body
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'|' | b'-' | b'_' | b'\''))
            {
                return None;
            }
            body.split('|')
                .try_fold(0, |mask, s| Some(mask | letter(s)?))
        }
        _ => None,
    }
}

fn record<K: Eq + std::hash::Hash>(index: &mut HashMap<K, Vec<usize>>, key: K, i: usize) {
    let bucket = index.entry(key).or_default();
    if bucket.last() != Some(&i) {
        bucket.push(i);
    }
}

impl<'a> Starts<'a> {
    pub(super) fn new(ts: &'a [Token]) -> Self {
        if ts.len() < 8 {
            return Self::default();
        }
        // Word lookups benefit even a sentence with few repeated words.
        // Grouping and probing all distinct tags need a longer document.
        let full = ts.len() >= 48;
        let mut lookup = HashMap::new();
        let mut groups = Vec::<Vec<usize>>::new();
        let mut heads = HashMap::new();
        let mut forms = HashMap::new();
        let mut other_folds = Vec::new();
        let mut tags = HashMap::new();
        for (i, t) in ts.iter().enumerate() {
            let mut add = |word: &'a str| {
                if !word.chars().all(basic) && other_folds.last() != Some(&i) {
                    other_folds.push(i);
                }
                record(&mut forms, folded(word), i);
                if let Some(b) = word.as_bytes().first() {
                    if b.is_ascii_alphabetic() {
                        record(&mut heads, b.to_ascii_lowercase(), i);
                    } else if !b.is_ascii() {
                        record(&mut heads, 0, i);
                    }
                }
            };
            add(t.raw);
            // Either set of readings can be requested. Index their union,
            // then let the original predicate check the selected analysis.
            let original = t.original_readings();
            let extra = if std::ptr::eq(t.readings.as_slice(), original) {
                &[]
            } else {
                original
            };
            for r in t.readings.iter().chain(extra) {
                add(&r.lemma);
                if full {
                    record(&mut tags, r.pos.as_str(), i);
                }
            }
            if t.lower != t.raw {
                add(&t.lower);
                // A language pack may normalize the surface independently
                // of Unicode lowercase. Literal tests inspect that value.
                record(&mut forms, Cow::Borrowed(t.lower.as_str()), i);
            }
            if !full {
                continue;
            }
            if t.readings.is_empty() || t.original_readings().is_empty() {
                record(&mut tags, "UNKNOWN", i);
            }
            if t.last {
                record(&mut tags, "SENT_END", i);
            }
            // Compare all fields read by a local Predicate, including
            // the lexical snapshot and case. Equal surface alone is unsafe.
            let signature = (
                t.raw,
                t.lower.as_str(),
                t.space,
                t.first,
                t.last,
                t.readings.as_slice(),
                t.original_readings(),
                t.chunks.as_slice(),
            );
            let slot = lookup.entry(signature).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[*slot].push(i);
        }
        // Little repetition: the normal linear path is cheaper.
        if groups.len() * 4 > ts.len() * 3 {
            groups.clear();
        }
        Self {
            groups,
            heads,
            forms,
            other_folds,
            tags,
            candidates: Vec::new(),
        }
    }

    fn indexed(&mut self, p: &Predicate, keys: Option<&str>, limit: usize) -> bool {
        if !p.negate && p.reference.is_none() {
            let mut include = |word: &str| {
                if let Some(indices) = self.forms.get(word) {
                    if self.candidates.len() + indices.len() > limit {
                        return false;
                    }
                    self.candidates.extend_from_slice(indices);
                }
                true
            };
            match &p.word {
                Test::Literal(s, false) => return include(s),
                Test::Literal(s, true) => return include(&folded(s)),
                Test::Regex(_) => {
                    if let Some(words) = keys {
                        if !words.split('|').all(include)
                            || self.candidates.len() + self.other_folds.len() > limit
                        {
                            return false;
                        }
                        self.candidates.extend_from_slice(&self.other_folds);
                        return true;
                    }
                }
                _ => {}
            }
            if let Some(mut mask) = initials(&p.word) {
                if let Some(indices) = self.heads.get(&0) {
                    if indices.len() > limit {
                        return false;
                    }
                    self.candidates.extend_from_slice(indices);
                }
                while mask != 0 {
                    let key = b'a' + mask.trailing_zeros() as u8;
                    mask &= mask - 1;
                    if let Some(indices) = self.heads.get(&key) {
                        if self.candidates.len() + indices.len() > limit {
                            return false;
                        }
                        self.candidates.extend_from_slice(indices);
                    }
                }
                return true;
            }
        }
        if self.tags.is_empty() || p.negate_tag || matches!(p.tag, Test::Any) {
            return false;
        }
        if let Test::Literal(tag, true) = &p.tag {
            if let Some(indices) = self.tags.get(tag.as_str()) {
                if indices.len() > limit {
                    return false;
                }
                self.candidates.extend_from_slice(indices);
            }
            return true;
        }
        for (tag, indices) in &self.tags {
            if p.tag.matches(tag, None) {
                if self.candidates.len() + indices.len() > limit {
                    return false;
                }
                self.candidates.extend_from_slice(indices);
            }
        }
        true
    }

    pub(super) fn sparse(
        &mut self,
        pattern: &Pattern,
        ts: &[Token],
        budget: &mut usize,
    ) -> Result<Option<&[usize]>> {
        let first = &pattern.parts[0];
        if first.min == 0 {
            return Ok(None);
        }
        self.candidates.clear();
        if !self.forms.is_empty()
            // A neighbour can exclude a candidate but never turn a
            // failed word/tag into a match. One conjunct is necessary;
            // one arm of a disjunction is not.
            && (first.tests.len() == 1 || first.all)
            && self.indexed(&first.tests[0], pattern.start_keys.as_deref(), ts.len() / 4)
        {
            self.candidates.sort_unstable();
            self.candidates.dedup();
            // Only prepay the failed first probe. The normal search still
            // examines every possible start in the original text order.
            *budget = budget
                .checked_sub(ts.len() - self.candidates.len())
                .ok_or("pattern work limit")?;
            return Ok(Some(&self.candidates));
        }
        if self.groups.is_empty() || !first.tests.iter().all(local) {
            return Ok(None);
        }
        self.candidates.clear();
        for positions in &self.groups {
            if first.accepts(ts, positions[0], &[], pattern.raw) {
                self.candidates.extend_from_slice(positions);
                if self.candidates.len() > ts.len() / 6 {
                    // Dense rules do not benefit from sorting and rechecking.
                    return Ok(None);
                }
            }
        }
        self.candidates.sort_unstable();
        *budget = budget
            .checked_sub(ts.len() - self.candidates.len())
            .ok_or("pattern work limit")?;
        Ok(Some(&self.candidates))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::{Cache, Document};
    use crate::{tokenize, Lexicon};

    #[test]
    fn pos_classes_preserve_paths_and_budget_including_repetitions_and_boundaries() {
        let lex = Lexicon::from_tsv("ra\tra\tN\nra\tri\tV\nka\tka\tN\n").unwrap();
        let input = "ra ka ra. ka ba! ka ra ka. ".repeat(10);
        let mut ts = tokenize(&lex, &input);
        ts[0].prefer(|s| s == "N");
        let ts = crate::tokens::anchored(ts);
        let mut pos = PosIndex::default();
        for (start, eligible) in [
            (r#"postag="N|V" min="1" max="3""#, true),
            (r#"postag="N" spacebefore="no""#, true),
            (r#"postag="UNKNOWN|SENT_END""#, true),
            (r#"postag="SENT_START|N" skip="1""#, true),
            (r#"postag="N" negate_pos="yes""#, true),
            (r#"postag="N" min="0""#, false),
            (r#"postag="N" chunk="B-VP""#, false),
        ] {
            for raw in ["yes", "no"] {
                let xml = format!(
                    r#"<pattern raw_pos="{raw}"><token postag_regexp="yes" {start}/><token>ka</token></pattern>"#
                );
                let pat = Pattern::parse(
                    Document::parse(&xml).unwrap().root_element(),
                    &mut Cache::new(),
                )
                .unwrap();
                let mut budget = 10_000;
                let starts = pos.starts(&pat, &ts, &mut budget).unwrap();
                assert_eq!(starts.is_some(), eligible && raw == "no", "{xml}");
                let Some(starts) = starts else { continue };
                let mut remaining = 10_000;
                let expected: Vec<_> = (0..ts.len())
                    .filter_map(|i| pat.find(&ts, i, &mut remaining).unwrap())
                    .collect();
                let actual: Vec<_> = starts
                    .iter()
                    .filter_map(|&i| {
                        let mut path = Vec::new();
                        pat.extend_from(&ts, i, &mut path, &mut budget, true)
                            .unwrap()
                            .then_some(path)
                    })
                    .collect();
                assert_eq!((actual, budget), (expected, remaining), "{xml}");
            }
        }
    }

    #[test]
    fn literals_prefer_normalized_surface_and_preserve_unicode_lowercasing() {
        for (expected, word, lower) in [
            ("mix", "MiX", None),
            ("kite", "Kite", None),
            ("i\u{307}", "İ", None),
            ("'s", "’s", Some("'s")),
        ] {
            assert!(Test::Literal(expected.into(), false).matches(word, lower));
        }
    }

    #[test]
    fn finite_keys_preserve_unicode_clitics_and_work_on_short_and_long_inputs() {
        for size in [32, 96] {
            let mut ts = Vec::new();
            for (i, raw) in ["n’t", "N'T", "teſt", "Kite", "Ёлка", "мёд", "med", "an"]
                .into_iter()
                .chain(std::iter::repeat("filler"))
                .take(size)
                .enumerate()
            {
                let mut token = Token::capture(raw, i * 8, i * 8 + raw.len());
                token.lower = raw.to_lowercase().replace('’', "'");
                ts.push(token);
            }
            let mut starts = Starts::new(&ts);
            for (body, expected) in [
                ("n't|no(t)?", 2),
                ("te(st|am)s?", 1),
                ("(ki|si)te", 1),
                ("[её]лк[аи]|м[её]д", 2),
                ("an?|the", 1),
            ] {
                let xml = format!(r#"<pattern><token regexp="yes">{body}</token></pattern>"#);
                let pat = Pattern::parse(
                    Document::parse(&xml).unwrap().root_element(),
                    &mut Cache::new(),
                )
                .unwrap();
                assert!(pat.start_keys.is_some(), "{body}");
                let mut budget = 1000;
                let candidates = starts.sparse(&pat, &ts, &mut budget).unwrap().unwrap();
                let search = |indices: &[usize], mut cost: usize| {
                    let paths: Vec<_> = indices
                        .iter()
                        .filter_map(|&i| pat.find(&ts, i, &mut cost).unwrap())
                        .collect();
                    (paths, cost)
                };
                let all: Vec<_> = (0..ts.len()).collect();
                let exhaustive = search(&all, 1000);
                assert_eq!(exhaustive.0.len(), expected, "{body}");
                assert_eq!(search(candidates, budget), exhaustive, "{body}");
            }
        }
    }

    #[test]
    fn full_keys_keep_nonstandard_folds_and_either_snapshot_but_not_distant_exceptions() {
        let lex = Lexicon::from_tsv("моря\tморе\tN\nморя\tморить\tV\n").unwrap();
        let text = format!("{}моря и Моря. ЧАЙ. teſt. small. tea.", "река ".repeat(70));
        let mut ts = tokenize(&lex, &text);
        for token in &mut ts {
            if token.lower == "моря" {
                token.prefer(|pos| pos == "N");
            }
        }
        let mut starts = Starts::new(&ts);
        for part in [
            r#"<token inflected="yes">морить</token>"#,
            r#"<token inflected="yes" regexp="yes">море|чай</token>"#,
            r#"<token inflected="yes" regexp="yes">мор(ить|е)|ча[йи]</token>"#,
            r#"<token case_sensitive="yes">Моря</token>"#,
            r#"<token regexp="yes">test|tea</token>"#,
            r#"<token>моря<exception scope="next">и</exception></token>"#,
            r#"<and><token regexp="yes">мОРя|чай</token><token postag="N"/></and>"#,
        ] {
            for raw in ["yes", "no"] {
                let xml = format!(r#"<pattern raw_pos="{raw}">{part}</pattern>"#);
                let pat = Pattern::parse(
                    Document::parse(&xml).unwrap().root_element(),
                    &mut Cache::new(),
                )
                .unwrap();
                let mut budget = 1000;
                let positions = starts.sparse(&pat, &ts, &mut budget).unwrap().unwrap();
                assert!(positions.len() < 10);
                let search = |indices: &[usize], mut cost: usize| {
                    let paths: Vec<_> = indices
                        .iter()
                        .filter_map(|i| pat.find(&ts, *i, &mut cost).unwrap())
                        .collect();
                    (paths, cost)
                };
                let all: Vec<_> = (0..ts.len()).collect();
                assert_eq!(search(positions, budget), search(&all, 1000), "{xml}");
            }
        }
    }

    #[test]
    fn mandatory_indices_are_conservative_for_alternation_folds_and_tag_snapshots() {
        let lex = Lexicon::from_tsv("ra\tra\tN\nra\tzoom\tV\nka\tka\tK\n").unwrap();
        let input = format!("{}ra Kite. Kite ra ax. zoo.", "ka ".repeat(60));
        let mut ts = tokenize(&lex, &input);
        for t in &mut ts {
            if t.raw == "ra" {
                t.prefer(|tag| tag == "N");
            }
        }
        let mut starts = Starts::new(&ts);
        for part in [
            r#"<token regexp="yes">ra|zoom</token>"#,
            r#"<token regexp="yes">z?ra</token>"#,
            r#"<token regexp="yes">x{0,1}ra</token>"#,
            r#"<token regexp="yes">z(oo|en)|ra</token>"#,
            r#"<token inflected="yes">zoom</token>"#,
            r#"<token regexp="yes">kite</token>"#,
            r#"<token postag="V|UNKNOWN" postag_regexp="yes"/>"#,
            r#"<token postag="SENT_END"/>"#,
            r#"<token postag="K" negate_pos="yes"/>"#,
        ] {
            for raw in ["yes", "no"] {
                let xml = format!(r#"<pattern raw_pos="{raw}">{part}</pattern>"#);
                let pat = Pattern::parse(
                    Document::parse(&xml).unwrap().root_element(),
                    &mut Cache::new(),
                )
                .unwrap();
                let mut budget = 10000;
                let all: Vec<_> = (0..ts.len()).collect();
                let sparse = starts
                    .sparse(&pat, &ts, &mut budget)
                    .unwrap()
                    .unwrap_or(&all);
                let search = |indices: &[usize], mut cost: usize| {
                    let paths: Vec<_> = indices
                        .iter()
                        .filter_map(|i| pat.find(&ts, *i, &mut cost).unwrap())
                        .collect();
                    (paths, cost)
                };
                assert_eq!(search(sparse, budget), search(&all, 10000), "{xml}");
            }
        }
    }

    #[test]
    fn pruning_retains_paths_order_and_cost_across_boundaries_and_different_readings() {
        let lex = Lexicon::from_tsv("ra\tra\tN\nra\tri\tV\nka\tka\tK\n").unwrap();
        let input = format!("{}ra ka. Ra ka. ra ra. ra ka.", "ka ka ka. ".repeat(30));
        let mut ts = tokenize(&lex, &input);
        let mut seen = 0;
        for t in &mut ts {
            if t.raw == "ra" {
                seen += 1;
                if seen == 1 {
                    t.prefer(|tag| tag == "N");
                }
                if seen == 2 {
                    t.chunks.push("B-VP");
                }
            }
        }
        let mut starts = Starts::new(&ts);
        for (fragment, sparse) in [
            (r#"<token postag="V"/><token>ka</token>"#, true),
            (r#"<token chunk="B-VP"/>"#, true),
            (r#"<token case_sensitive="yes">Ra</token>"#, true),
            (
                r#"<token postag="V"><exception>Ra</exception></token>"#,
                true,
            ),
            (r#"<token>absent</token>"#, true),
            (r#"<token min="0">ra</token><token>ka</token>"#, false),
            (
                r#"<token>ra<exception scope="next">ka</exception></token>"#,
                true,
            ),
            (r#"<token>ka</token>"#, false),
        ] {
            for raw in ["yes", "no"] {
                let xml = format!(r#"<pattern raw_pos="{raw}">{fragment}</pattern>"#);
                let pat = Pattern::parse(
                    Document::parse(&xml).unwrap().root_element(),
                    &mut Cache::new(),
                )
                .unwrap();
                let mut cost = 10000;
                let subset = starts.sparse(&pat, &ts, &mut cost).unwrap();
                assert_eq!(subset.is_some(), sparse, "{xml}");
                let all: Vec<_> = (0..ts.len()).collect();
                let search = |indices: &[usize], mut remaining: usize| {
                    let paths: Vec<_> = indices
                        .iter()
                        .filter_map(|i| pat.find(&ts, *i, &mut remaining).unwrap())
                        .collect();
                    (paths, remaining)
                };
                assert_eq!(
                    search(subset.unwrap_or(&all), cost),
                    search(&all, 10000),
                    "{xml}"
                );
                if sparse {
                    assert!(starts.sparse(&pat, &ts, &mut 0).is_err());
                }
            }
        }
    }
}
