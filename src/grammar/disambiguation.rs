//! Ordered, fixed-width context rules. Only down-select existing readings;
//! never synthesize a tag or change the underlying dictionary.
use super::{elements, io, Cache, Document, Element, HashSet, Pattern, Result, Test, Token};

#[derive(Default)]
pub(crate) struct Rules(Vec<Rule>);

struct Rule {
    pattern: Pattern,
    keep: bool,
    pos: Test,
}

impl Rules {
    pub(crate) fn parse(xml: &str) -> io::Result<Self> {
        let doc = Document::parse(xml).map_err(io::Error::other)?;
        let root = doc.root_element();
        if !root.has_tag_name("rules")
            || root.attributes().len() != 0
            || root
                .children()
                .any(|n| n.is_text() && !n.text().unwrap_or("").trim().is_empty())
            || root.descendants().any(|n| {
                n.is_element()
                    && (n.tag_name().namespace().is_some()
                        || n.attributes().any(|a| a.namespace().is_some()))
            })
        {
            return Err(io::Error::other("expected disambiguation rules"));
        }
        let mut rules = vec![];
        let mut ids = HashSet::new();
        let mut cache = Cache::new();
        for rule in elements(root) {
            let id = rule.attribute("id").unwrap_or("").trim();
            if !rule.has_tag_name("rule")
                || rule.attributes().len() != 1
                || id.is_empty()
                || !ids.insert(id)
                || rules.len() >= 128
            {
                return Err(io::Error::other(
                    "expected up to 128 uniquely named context rules",
                ));
            }
            rules.push(
                Rule::compile(rule, &mut cache)
                    .map_err(|e| io::Error::other(format!("{id}: {e}")))?,
            );
        }
        if rules.is_empty() {
            return Err(io::Error::other("no context rules"));
        }
        Ok(Self(rules))
    }

    pub(crate) fn apply(&self, tokens: &mut [Token]) {
        if self.0.is_empty() {
            return;
        }
        for sentence in tokens.split_inclusive_mut(|t| t.last) {
            for rule in &self.0 {
                let p = &rule.pattern;
                let Some(last) = sentence.len().checked_sub(p.parts.len()) else {
                    continue;
                };
                for start in 0..=last {
                    let target = start + p.mark.start;
                    if sentence[target].readings.len() < 2 {
                        continue;
                    }
                    let matches = p.parts.iter().enumerate().all(|(i, part)| {
                        let test =
                            |pred: &super::Predicate| pred.matches(sentence, start + i, &[], p.raw);
                        if part.all {
                            part.tests.iter().all(test)
                        } else {
                            part.tests.iter().any(test)
                        }
                    });
                    if matches {
                        sentence[target].prefer(|tag| rule.pos.matches(tag, None) == rule.keep);
                    }
                }
            }
        }
    }
}

impl Rule {
    fn compile(rule: Element, cache: &mut Cache) -> Result<Self> {
        let mut children = elements(rule);
        let pat = children
            .next()
            .filter(|n| n.has_tag_name("pattern"))
            .ok_or("expected pattern")?;
        let action = children
            .next()
            .filter(|n| n.has_tag_name("disambig"))
            .ok_or("expected disambig")?;
        if children.next().is_some()
            || elements(action).next().is_some()
            || action
                .attributes()
                .any(|a| !matches!(a.name(), "action" | "postag"))
        {
            return Err("unsupported context action");
        }
        // This pass precedes chunking and virtual SENT_START tokens. Reject
        // unsupported inputs instead of compiling a rule that never runs.
        for n in rule.descendants() {
            if n.is_text()
                && !n.text().unwrap_or("").trim().is_empty()
                && !n
                    .parent()
                    .is_some_and(|p| matches!(p.tag_name().name(), "token" | "exception"))
            {
                return Err("unexpected text");
            }
        }
        for n in pat.descendants().filter(|n| n.is_element()) {
            let valid = match n.tag_name().name() {
                "pattern" => {
                    n == pat
                        && n.attributes().all(|a| {
                            matches!(a.name(), "raw_pos" | "case_sensitive")
                                && matches!(a.value(), "yes" | "no")
                        })
                }
                "marker" | "and" | "or" => n.attributes().len() == 0,
                "token" | "exception" => n.attributes().all(|a| match a.name() {
                    "postag" => !a.value().contains("SENT_START"),
                    "regexp" | "postag_regexp" | "negate" | "negate_pos" | "inflected"
                    | "case_sensitive" | "spacebefore" => matches!(a.value(), "yes" | "no"),
                    "scope" => n.has_tag_name("exception"),
                    _ => false,
                }),
                _ => false,
            };
            if !valid {
                return Err("unsupported context predicate");
            }
        }
        let pattern = Pattern::parse(pat, cache)?;
        if pattern.parts.len() > 16
            || pattern.mark.len() != 1
            || !elements(pat).any(|n| n.has_tag_name("marker"))
        {
            return Err("expected one marked token and at most 16 positions");
        }
        let keep = match action.attribute("action") {
            Some("filter") => true,
            Some("remove") => false,
            _ => return Err("expected filter or remove"),
        };
        let pos = action
            .attribute("postag")
            .filter(|s| !s.trim().is_empty())
            .ok_or("missing POS")?;
        Ok(Self {
            pattern,
            keep,
            pos: Test::parse(pos, true, true, cache)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{tokenize, Lexicon};

    #[test]
    fn ordered_context_uses_previous_results_without_losing_originals_or_crossing_boundaries() {
        let data = "la\tla\tD\nva\tva\tV\nva\tva\tN\nva\tva\tA\nlo\tlo\tN\nlo\tlo\tV\n";
        let lex = Lexicon::from_tsv(data).unwrap().with_disambiguation(r#"<rules>
        <rule id="a"><pattern><token postag="D"/><marker><token postag="N"/></marker></pattern>
        <disambig action="remove" postag="V"/></rule>
        <rule id="b"><pattern><marker><token postag="V" negate_pos="yes"/></marker><token>lo</token></pattern>
        <disambig action="filter" postag="A"/></rule>
        <rule id="c"><pattern><and><token postag="A"/><token postag="V" negate_pos="yes"/></and>
        <marker><token><exception scope="next">la</exception></token></marker></pattern>
        <disambig action="remove" postag="N"/></rule>
        <rule id="d"><pattern><marker><token>va</token></marker></pattern>
        <disambig action="remove" postag=".*"/></rule></rules>"#).unwrap();
        let ts = tokenize(&lex, "la va lo. la\n\nva lo. la va lo la");
        assert_eq!(ts[1].readings[0].pos, "A");
        assert_eq!(ts[1].original_readings(), lex.analyze("va"));
        assert_eq!(ts[2].readings[0].pos, "V");
        assert_eq!(ts[5].readings.len(), 3);
        assert_eq!(ts[6].readings.len(), 2);
        assert_eq!(ts[10].readings.len(), 2);
    }

    #[test]
    fn malformed_or_unsupported_actions_reject_the_file() {
        let valid = r#"<rules><rule id="a"><pattern><marker><token>lo</token></marker></pattern><disambig action="filter" postag="N"/></rule></rules>"#;
        for invalid in [
            valid.replace("filter", "replace"),
            valid.replace("<token>", "<token skip=\"2\">"),
            valid.replace("lo", "lo<match/>"),
            valid.replace("lo", "lo</token><token>le"),
            valid.replace("</rule>", "<filter/></rule>"),
            valid.replace("N", "["),
        ] {
            assert!(super::Rules::parse(&invalid).is_err(), "{invalid}");
        }
    }
}
