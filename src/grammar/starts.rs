//! Request-local negative index for the immutable grammar pass. A failed
//! mandatory first part costs exactly one step of Pattern::extend. Only
//! that failure is reusable: the tail always sees the actual position.
use super::{Pattern, Predicate, Result, Test, Token};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Starts<'a> {
    groups: Vec<Vec<usize>>,
    candidates: Vec<usize>,
    heads: HashMap<u8, Vec<usize>>,
    tags: HashMap<&'a str, Vec<usize>>,
}

fn local(p: &Predicate) -> bool {
    p.reference.is_none()
        && p.exceptions
            .iter()
            .all(|(delta, guard)| *delta == 0 && local(guard))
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
        if ts.len() < 48 {
            return Self::default();
        }
        let mut lookup = HashMap::new();
        let mut groups = Vec::<Vec<usize>>::new();
        let mut heads = HashMap::new();
        let mut tags = HashMap::new();
        for (i, t) in ts.iter().enumerate() {
            let mut add = |word: &str| {
                if let Some(b) = word.as_bytes().first() {
                    if b.is_ascii_alphabetic() {
                        record(&mut heads, b.to_ascii_lowercase(), i);
                    } else if !b.is_ascii() {
                        record(&mut heads, 0, i);
                    }
                }
            };
            add(t.raw);
            add(&t.lower);
            // Either set of readings can be requested. Index their union,
            // then let the original predicate check the selected analysis.
            for r in t.readings.iter().chain(t.original_readings()) {
                add(&r.lemma);
                record(&mut tags, r.pos.as_str(), i);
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
            tags,
            candidates: Vec::new(),
        }
    }

    fn indexed(&mut self, p: &Predicate, limit: usize) -> bool {
        if !p.negate && p.reference.is_none() {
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
        if p.negate_tag || matches!(p.tag, Test::Any) {
            return false;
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
        if first.min == 0 || !first.tests.iter().all(local) {
            return Ok(None);
        }
        self.candidates.clear();
        if !self.tags.is_empty()
            && first.tests.len() == 1
            && self.indexed(&first.tests[0], ts.len() / 4)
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
        if self.groups.is_empty() {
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
                false,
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
