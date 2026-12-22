//! Request-local negative index for the immutable grammar pass. A failed
//! mandatory first part costs exactly one step of Pattern::extend. Only
//! that failure is reusable: the tail always sees the actual position.
use super::{Pattern, Predicate, Result, Token};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Starts {
    groups: Vec<Vec<usize>>,
    candidates: Vec<usize>,
}

fn local(p: &Predicate) -> bool {
    p.reference.is_none()
        && p.exceptions
            .iter()
            .all(|(delta, guard)| *delta == 0 && local(guard))
}

impl Starts {
    pub(super) fn new(ts: &[Token]) -> Self {
        if ts.len() < 48 {
            return Self::default();
        }
        let mut lookup = HashMap::new();
        let mut groups = Vec::<Vec<usize>>::new();
        for (i, t) in ts.iter().enumerate() {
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
            candidates: Vec::new(),
        }
    }

    pub(super) fn sparse(
        &mut self,
        pattern: &Pattern,
        ts: &[Token],
        budget: &mut usize,
    ) -> Result<Option<&[usize]>> {
        let first = &pattern.parts[0];
        if self.groups.is_empty() || first.min == 0 || !first.tests.iter().all(local) {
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
