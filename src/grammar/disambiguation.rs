//! Ordered disambiguation pass. Grammar and context use the same bounded
//! matcher; context changes readings, not text or byte ranges.
use super::{
    elements, io, Cache, Capture, Document, Element, Filter, HashSet, Lexicon, Pattern, Result,
    Test, Token,
};
use std::sync::Arc;

mod action;
use action::Action;

const MAX_RULES: usize = 2048;
const BUDGET: usize = 12_000_000;

/// A reusable set of trusted XML rules for contextual morphological analysis.
/// Compiled independently of the dictionary and of user-visible diagnostics.
#[derive(Default)]
pub struct Rules {
    rules: Vec<Rule>,
    needs_chunks: bool,
    needs_anchor: bool,
    penn_quotes: bool,
}

struct Rule {
    pattern: Pattern,
    barriers: Vec<Arc<Pattern>>,
    filter: Option<Filter>,
    action: Action,
}

impl Rules {
    /// Parse a complete document or reject it. Unsupported constructs
    /// (including exclusions) never degrade to unconditional matches.
    pub fn parse(xml: &str) -> io::Result<Self> {
        if xml.len() > 4 * 1024 * 1024 {
            return Err(io::Error::other("context XML too large"));
        }
        let doc = Document::parse(xml).map_err(io::Error::other)?;
        let root = doc.root_element();
        if !root.has_tag_name("rules")
            || root.attributes().any(|a| {
                !matches!(
                    (a.namespace(), a.name()),
                    (None, "lang")
                        | (
                            Some("http://www.w3.org/2001/XMLSchema-instance"),
                            "noNamespaceSchemaLocation"
                        )
                )
            })
            || root.descendants().any(|n| {
                n.is_element()
                    && (n.tag_name().namespace().is_some()
                        || n != root && n.attributes().any(|a| a.namespace().is_some()))
            })
            || root
                .descendants()
                .filter(|n| n.is_text() && !n.text().unwrap_or("").trim().is_empty())
                .any(|n| {
                    !n.parent().is_some_and(|p| {
                        matches!(p.tag_name().name(), "token" | "exception" | "wd")
                    }) && !n.ancestors().any(|p| p.has_tag_name("example"))
                })
        {
            return Err(io::Error::other("expected disambiguation rules"));
        }
        let mut result = Self::default();
        result.penn_quotes = root.descendants().any(|n| {
            (n.has_tag_name("token") || n.has_tag_name("exception"))
                && n.attribute("postag")
                    .is_some_and(|tag| tag.contains("``") || tag.contains("''"))
        });
        let mut ids = HashSet::new();
        let mut features = HashSet::new();
        let mut cache = Cache::new();
        for entry in elements(root) {
            if entry.has_tag_name("unification") {
                // Definitions are resolved by Pattern::parse against this document.
                let mut types = HashSet::new();
                if entry.attributes().len() != 1
                    || !entry
                        .attribute("feature")
                        .is_some_and(|id| !id.trim().is_empty() && features.insert(id))
                    || elements(entry).next().is_none()
                    || elements(entry).count() > 64
                    || elements(entry).any(|part| {
                        !part.has_tag_name("equivalence")
                            || part.attributes().len() != 1
                            || !part
                                .attribute("type")
                                .is_some_and(|id| !id.trim().is_empty() && types.insert(id))
                            || elements(part).count() != 1
                            || !elements(part).all(|t| {
                                t.has_tag_name("token")
                                    && elements(t).next().is_none()
                                    && t.text().unwrap_or_default().trim().is_empty()
                                    && t.attributes().all(|a| match a.name() {
                                        "postag" => !a.value().trim().is_empty(),
                                        "postag_regexp" => matches!(a.value(), "yes" | "no"),
                                        _ => false,
                                    })
                                    && t.attribute("postag").is_some_and(|s| {
                                        Test::parse(
                                            s,
                                            super::yes(t, "postag_regexp"),
                                            true,
                                            &mut cache,
                                        )
                                        .is_ok()
                                    })
                            })
                    })
                {
                    return Err(io::Error::other("invalid context unification"));
                }
                continue;
            }
            let id = entry.attribute("id").unwrap_or("").trim();
            if !matches!(entry.tag_name().name(), "rule" | "rulegroup")
                || id.is_empty()
                || !ids.insert(id)
                || entry
                    .attributes()
                    .any(|a| !matches!(a.name(), "id" | "name"))
            {
                return Err(io::Error::other(
                    "expected a unique context rule or group ID",
                ));
            }
            let group = entry.has_tag_name("rulegroup");
            let mut barriers = Vec::new();
            let mut count = 0;
            let children = if group {
                elements(entry).collect::<Vec<_>>()
            } else {
                vec![entry]
            };
            for rule in children {
                if group && rule.has_tag_name("antipattern") && count == 0 {
                    barriers.push(Arc::new(
                        pattern(rule, &mut cache).map_err(io::Error::other)?,
                    ));
                    continue;
                }
                if !rule.has_tag_name("rule")
                    || group
                        && rule
                            .attributes()
                            .any(|a| !matches!(a.name(), "name" | "id"))
                    || group
                        && rule.attribute("id").is_some_and(|nested| {
                            nested.trim().is_empty() || !ids.insert(nested.trim())
                        })
                    || result.len() >= MAX_RULES
                {
                    return Err(io::Error::other(format!(
                        "{id}: unexpected group child or excessive context rules"
                    )));
                }
                count += 1;
                let compiled = Rule::compile(rule, &barriers, &mut cache)
                    .map_err(|e| io::Error::other(format!("{id}/{count}: {e}")))?;
                for p in std::iter::once(&compiled.pattern)
                    .chain(compiled.barriers.iter().map(AsRef::as_ref))
                {
                    for t in p.parts.iter().flat_map(|part| &part.tests) {
                        result.needs_anchor |=
                            t.anchor || t.exceptions.iter().any(|(_, e)| e.anchor);
                        result.needs_chunks |= t.uses_chunks();
                    }
                }
                result.rules.push(compiled);
            }
            if count == 0 {
                return Err(io::Error::other("empty context group"));
            }
        }
        if result.is_empty() {
            return Err(io::Error::other("no context rules"));
        }
        Ok(result)
    }

    /// Number of executable rows, including individual members of groups.
    pub fn len(&self) -> usize {
        self.rules.len()
    }
    /// Whether the pass is disabled.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
    pub(crate) fn needs_chunks(&self) -> bool {
        self.needs_chunks
    }

    /// Apply once to native tokens, with their existing chunk annotations.
    /// No dictionary or shared cache is mutated. Discard the slice on error.
    pub fn apply(&self, lex: &Lexicon, tokens: &mut [Token]) -> Result<()> {
        if tokens.iter().any(|t| t.raw.is_empty()) {
            return Err("context requires unanchored tokens");
        }
        let mut budget = BUDGET;
        if !self.penn_quotes || lex.lang != crate::Language::English {
            return self.run(lex, tokens, &mut budget);
        }
        // Only a context document using Penn quote tags needs these
        // candidates. Unresolved pairs are not evidence of either type
        // of quotation mark (e.g. an inch mark in a measurement).
        let mut quotes = Vec::new();
        for (index, t) in tokens.iter_mut().enumerate() {
            if t.raw == "\"" && !t.has("``") && !t.has("''") {
                let mut readings = t.readings.clone();
                readings.extend(["``", "''"].map(|pos| crate::Reading {
                    lemma: t.raw.into(),
                    pos: pos.into(),
                }));
                t.set_readings(readings);
                quotes.push(index);
            }
        }
        let result = self.run(lex, tokens, &mut budget);
        for index in quotes {
            let t = &mut tokens[index];
            if result.is_err() {
                t.readings = t.original_readings().to_vec();
            } else if t.has("``") && t.has("''") {
                t.readings
                    .retain(|r| !matches!(r.pos.as_str(), "``" | "''"));
            }
        }
        result
    }

    fn run(&self, lex: &Lexicon, tokens: &mut [Token], budget: &mut usize) -> Result<()> {
        let mut scratch = Vec::new();
        // Keep one sentence buffer per pass; never retain text across requests.
        let mut anchored = Vec::new();
        for sentence in tokens.split_inclusive_mut(|t| t.last) {
            if self.needs_anchor {
                crate::tokens::append_anchored(
                    &mut anchored,
                    sentence.iter_mut().map(std::mem::take),
                );
                let outcome = self.sentence(lex, &mut anchored, budget, &mut scratch);
                for (dest, token) in sentence
                    .iter_mut()
                    .zip(anchored.drain(..).filter(|t| !t.raw.is_empty()))
                {
                    *dest = token;
                }
                outcome?;
            } else {
                self.sentence(lex, sentence, budget, &mut scratch)?;
            }
        }
        Ok(())
    }

    fn sentence(
        &self,
        lex: &Lexicon,
        ts: &mut [Token],
        budget: &mut usize,
        path: &mut Vec<Capture>,
    ) -> Result<()> {
        for rule in &self.rules {
            let pattern = &rule.pattern;
            let first = &pattern.parts[0];
            'start: for start in 0..ts.len() {
                if first.min > 0 && first.tests.len() == 1 {
                    let p = &first.tests[0];
                    if !p.inflected && !p.negate && p.reference.is_none() {
                        if let Test::Literal(value, false) = &p.word {
                            if ts[start].lower != *value {
                                continue;
                            }
                        }
                    }
                }
                path.clear();
                if !pattern.extend(ts, start, path, budget)? {
                    continue;
                }
                let Some((a, b)) = pattern.span(path, ts) else {
                    continue;
                };
                for anti in &rule.barriers {
                    let bound = anti.parts.iter().fold(0usize, |n, part| {
                        n.saturating_add(part.max).saturating_add(part.skip)
                    });
                    for pos in a.saturating_sub(bound)..=b {
                        if let Some(hit) = anti.find(ts, pos, budget)? {
                            if anti
                                .span(&hit, ts)
                                .is_some_and(|(left, right)| left <= b && right >= a)
                            {
                                continue 'start;
                            }
                        }
                    }
                }
                if let Some(filter) = &rule.filter {
                    if !filter.partial_matches(ts, path, lex) {
                        continue;
                    }
                }
                rule.action.apply(pattern, path, ts, budget)?;
            }
        }
        Ok(())
    }
}

fn pattern(n: Element, cache: &mut Cache) -> Result<Pattern> {
    for node in n.descendants().filter(|e| e.is_element()) {
        let valid = match node.tag_name().name() {
            "pattern" | "antipattern" => {
                node == n
                    && node.attributes().all(|a| {
                        matches!(a.name(), "raw_pos" | "case_sensitive")
                            && matches!(a.value(), "yes" | "no")
                    })
            }
            "marker" | "and" | "or" | "unify-ignore" => node.attributes().len() == 0,
            "unify" => node
                .attributes()
                .all(|a| a.name() == "negate" && matches!(a.value(), "yes" | "no")),
            "feature" => {
                node.attributes().len() == 1
                    && node.has_attribute("id")
                    && elements(node).next().is_none()
            }
            "match" => {
                node.parent().is_some_and(|p| p.has_tag_name("token"))
                    && elements(node).next().is_none()
            }
            "token" | "exception" => node.attributes().all(|a| match a.name() {
                "postag" | "chunk" | "chunk_re" => true,
                "regexp" | "postag_regexp" | "negate" | "negate_pos" | "inflected"
                | "case_sensitive" | "spacebefore" => matches!(a.value(), "yes" | "no"),
                "scope" => node.has_tag_name("exception"),
                "min" | "max" | "skip" => node.has_tag_name("token"),
                _ => false,
            }),
            _ => false,
        };
        if !valid {
            return Err("unsupported context predicate");
        }
    }
    let mut pat = Pattern::parse(n, cache)?;
    for test in pat.parts.iter_mut().flat_map(|part| &mut part.tests) {
        test.lexical_context = true;
        for (_, exception) in &mut test.exceptions {
            exception.lexical_context = true;
        }
    }
    if pat.parts.iter().all(|part| part.min == 0)
        || pat.parts.last().is_some_and(|part| part.skip != 0)
        || pat.parts.iter().enumerate().any(|(i, part)| {
            part.max > 32
                || part
                    .tests
                    .iter()
                    .any(|p| p.reference.as_ref().is_some_and(|(index, ..)| *index >= i))
        })
    {
        return Err("invalid context width, reference or terminal skip");
    }
    Ok(pat)
}

impl Rule {
    fn compile(rule: Element, inherited: &[Arc<Pattern>], cache: &mut Cache) -> Result<Self> {
        let mut barriers = inherited.to_owned();
        let mut explicit_marker = false;
        let (mut pat, mut filter, mut action) = (None, None, None);
        for n in elements(rule) {
            match n.tag_name().name() {
                "antipattern" => barriers.push(Arc::new(pattern(n, cache)?)),
                "pattern" if pat.is_none() => {
                    explicit_marker = n.descendants().any(|e| e.has_tag_name("marker"));
                    pat = Some(pattern(n, cache)?);
                }
                "disambig" if action.is_none() => action = Some(n),
                "filter"
                    if filter.is_none()
                        && n.attributes().len() == 2
                        && elements(n).next().is_none() =>
                {
                    let allowed = matches!(n.attribute("class"),
                        Some("org.languagetool.rules.en.NoDisambiguationEnglishPartialPosTagFilter"
                        | "org.languagetool.rules.ru.NoDisambiguationRussianPartialPosTagFilter"));
                    if !allowed {
                        return Err("unsupported context filter");
                    }
                    filter = Some(Filter::parse(n)?);
                }
                "example"
                    if n.descendants()
                        .skip(1)
                        .filter(|e| e.is_element())
                        .all(|e| e.has_tag_name("marker")) => {}
                _ => return Err("unsupported or duplicate context element"),
            }
        }
        let mut pattern = pat.ok_or("missing pattern")?;
        let action = action.ok_or("missing disambig")?;
        // Single-target operations with an implicit marker refer to the
        // first position; the rest of the pattern supplies right context.
        if !explicit_marker
            && (action.attribute("action") == Some("filter")
                || action.has_attribute("postag") && !action.has_attribute("action"))
        {
            pattern.mark = 0..1;
        }
        if let Some(Filter::Partial { index, find, .. }) = &filter {
            if *index >= pattern.parts.len() || find.captures_len() < 2 {
                return Err("invalid partial filter");
            }
        }
        let action = Action::parse(action, &pattern, cache)?;
        Ok(Self {
            pattern,
            barriers,
            filter,
            action,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{tokenize, Lexicon};

    #[test]
    fn context_positions_respect_anchors_gaps_group_exclusions_and_chunk_snapshots() {
        let lex = Lexicon::from_tsv("sun\tsun\tN\nsun\tsun\tV\n").unwrap();
        let rules=super::Rules::parse(r#"<rules>
        <rulegroup id="stem">
          <antipattern><token>sun</token><token>block</token></antipattern>
          <rule><pattern><token postag="SENT_START"/><token skip="2">a<exception scope="next">stop</exception></token>
             <token min="0" max="2">z</token><marker><token chunk="B-VP">sun</token></marker></pattern>
             <disambig action="filter" postag="V"/></rule>
        </rulegroup></rules>"#).unwrap();
        assert_eq!(rules.len(), 1);
        for (s, expected) in [
            ("a sun", 1),
            ("a b c z z sun", 1),
            ("a stop sun", 2),
            ("a x stop z sun", 2),
            ("a z sun block", 2),
            ("a b c d sun", 2),
            ("b a sun", 2),
            ("a\n\nsun", 2),
        ] {
            let mut ts = tokenize(&lex, s);
            ts.iter_mut()
                .find(|t| t.raw == "sun")
                .unwrap()
                .chunks
                .push("B-VP");
            rules.apply(&lex, &mut ts).unwrap();
            let t = ts.iter().find(|t| t.raw == "sun").unwrap();
            assert_eq!(t.readings.len(), expected, "{s}");
            assert_eq!(&s[t.start..t.end], "sun");
        }
        let mut ts = tokenize(&lex, "a sun");
        assert!(rules.run(&lex, &mut ts, &mut 1).is_err());
        assert_eq!(ts[0].raw, "a");

        let text = "a sun. b sun. a z sun.";
        let mut ts = tokenize(&lex, text);
        for t in ts.iter_mut().filter(|t| t.raw == "sun") {
            t.chunks.push("B-VP");
        }
        rules.apply(&lex, &mut ts).unwrap();
        let counts: Vec<_> = ts
            .iter()
            .map(|t| {
                assert_eq!(t.raw, &text[t.start..t.end]);
                t
            })
            .filter(|t| t.raw == "sun")
            .map(|t| t.readings.len())
            .collect();
        assert_eq!(counts, [1, 2, 1]);
    }

    #[test]
    fn edits_preserve_lexical_evidence_and_do_not_rewrite_skipped_words() {
        let data = "lo\tla\tN\nlo\tli\tN\nmo\tmo\tV\n";
        let lex=Lexicon::from_tsv(data).unwrap().with_disambiguation(r#"<rules>
        <rule id="r"><pattern><token>lo</token></pattern><disambig action="remove"><wd lemma="li"/></disambig></rule>
        <rule id="a"><pattern><token>mo</token></pattern><disambig action="add"><wd pos="A" lemma="mi"/></disambig></rule>
        <rule id="s"><pattern><token postag="A"/><marker><token>na</token></marker></pattern><disambig postag="B"/></rule>
        <rule id="p"><pattern><token skip="1">xi</token><token>yi</token></pattern>
          <disambig action="replace"><wd pos="X"/><wd lemma="yy" pos="Y"/></disambig></rule>
        <rule id="i"><pattern><token postag="Y"/></pattern><disambig action="ignore_spelling"/></rule>
        <rule id="m"><pattern><token>lo</token><marker><token>mo</token></marker></pattern><disambig><match no="1" postag="N"/></disambig></rule>
        </rules>"#).unwrap();
        let ts = tokenize(&lex, "lo mo na xi mo yi");
        assert_eq!(ts[0].readings.len(), 1);
        assert_eq!(ts[0].readings[0].lemma, "la");
        assert_eq!(ts[1].readings, ts[0].readings);
        assert_eq!(ts[1].original_readings(), lex.analyze("mo"));
        assert_eq!(ts[2].readings[0].pos, "B");
        assert!(ts[2].original_readings().is_empty());
        assert_eq!(ts[3].readings[0].pos, "X");
        assert_eq!(ts[4].readings.len(), 2);
        assert_eq!(ts[5].readings[0].lemma, "yy");
        assert!(ts[5].ignore_spelling && !ts[4].ignore_spelling);
    }

    #[test]
    fn filterall_and_unify_select_consistent_tags_only() {
        let lex=Lexicon::from_tsv("ka\tka\tD\nka\tka\tV\nli\tli\tA\nli\tli\tN\ntu\ttu\tS\ntu\ttu\tP\nzi\tzi\tP\n").unwrap()
        .with_disambiguation(r#"<rules>
        <unification feature="number"><equivalence type="s"><token postag="S"/></equivalence>
         <equivalence type="p"><token postag="P"/></equivalence></unification>
        <rule id="a"><pattern><token postag="D"/><token postag="A"/></pattern><disambig action="filterall"/></rule>
        <rule id="b"><pattern><marker><unify><feature id="number"/><token>tu</token><token>zi</token></unify></marker></pattern>
            <disambig action="unify"/></rule></rules>"#).unwrap();
        let ts = tokenize(&lex, "ka li tu zi");
        assert_eq!(
            ts.iter()
                .map(|t| t.readings[0].pos.as_str())
                .collect::<Vec<_>>(),
            ["D", "A", "P", "P"]
        );
        assert!(ts.iter().all(|t| t.readings.len() == 1));
    }

    #[test]
    fn partial_word_filters_require_a_dictionary_reading() {
        let lex=Lexicon::from_tsv("abc\tabc\tN\n").unwrap()
        .with_disambiguation(r#"<rules><rule id="a">
        <pattern><token regexp="yes">.*-xyz</token></pattern>
        <filter class="org.languagetool.rules.en.NoDisambiguationEnglishPartialPosTagFilter" args="no:1 regexp:(.*)-xyz postag_regexp:N"/>
        <disambig action="ignore_spelling"/></rule></rules>"#).unwrap();
        let ts = tokenize(&lex, "abc-xyz def-xyz");
        assert!(ts[0].ignore_spelling && !ts[1].ignore_spelling);
    }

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
    fn contexts_require_a_single_lexical_reading_and_default_to_the_first_target() {
        let lex=Lexicon::from_tsv("lays\tlay\tV\nlays\tlaying\tN\n").unwrap().with_disambiguation(
            r#"<rules><rulegroup id="words">
            <rule id="source"><pattern><token inflected="yes" postag="N">lay</token></pattern>
              <disambig postag="X"/></rule>
            <rule><pattern><token inflected="yes">lays</token></pattern><disambig postag="X"/></rule>
            <rule><pattern><token inflected="yes" postag="V">lay</token>
              <token postag_regexp="yes" postag="UNKNOWN|^(?![VN]).*"/></pattern>
              <disambig action="filter" postag="V"/></rule>
            </rulegroup></rules>"#).unwrap();
        let ts = tokenize(&lex, "lays lays unknown");
        assert_eq!(ts[0].readings.len(), 2);
        assert_eq!(ts[1].readings.len(), 1);
        assert_eq!(ts[1].readings[0].pos, "V");
        assert!(ts[2].readings.is_empty());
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
            valid.replace("<rules>",r#"<rules><unification feature="x"><equivalence type="s"><token postag="A"/></equivalence></unification><unification feature="x"><equivalence type="p"><token postag="B"/></equivalence></unification>"#),
        ] {
            assert!(super::Rules::parse(&invalid).is_err(), "{invalid}");
        }
    }
}
