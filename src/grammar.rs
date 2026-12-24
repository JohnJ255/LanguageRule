//! Conservative importer. Unsupported nodes disable the entire containing
//! rule, including when the unsupported node belongs to a group exclusion.
use crate::{morphology::title, tokens::Token, Finding, Language, Lexicon, Speller};
use regex::{Regex, RegexBuilder};
use roxmltree::{Document, Node, ParsingOptions};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io,
    sync::Arc,
};

type Result<T> = std::result::Result<T, &'static str>;
type Element<'a> = Node<'a, 'a>;
type Cache = HashMap<(String, bool), Arc<Regex>>;

#[derive(Default, Serialize)]
pub struct Coverage {
    pub total: usize,
    pub off: usize,
    pub compiled: usize,
    /// Compiled rows that depend on the provisional, rule-based chunker.
    pub heuristic_chunks: usize,
    pub unsupported: BTreeMap<String, usize>,
    pub exclusions: Vec<String>,
}

enum Test {
    Any,
    Literal(String, bool),
    Regex(Arc<Regex>),
    Unless(Arc<Regex>, Box<Test>),
    Either(Box<Test>, Box<Test>),
}

impl Test {
    fn parse(text: &str, re: bool, sensitive: bool, cache: &mut Cache) -> Result<Self> {
        if text.is_empty() {
            return Ok(Self::Any);
        }
        if !re {
            return Ok(Self::Literal(
                if sensitive {
                    text.into()
                } else {
                    text.to_lowercase()
                },
                sensitive,
            ));
        }
        let mut normalized = context::normalize(text);
        // Case-insensitive literal words must not erase a caller's
        // explicit test for a capital or a lowercase character.
        if !sensitive && normalized.contains(r"\p{L") {
            for class in [r"\p{Lu}", r"\p{Ll}", r"\p{Lt}"] {
                if !normalized.contains(&format!("[{class}"))
                    && !normalized.contains(&format!("{class}]"))
                {
                    normalized = normalized.replace(class, &format!("(?-i:{class})"));
                }
            }
        }
        let text = normalized.as_str();
        // A literal first branch can precede an anchored exclusion.
        // Split only at a proven top-level alternation; never reinterpret
        // escaped bars, grouping or nested regexes as separate branches.
        if let Some((head, tail)) = text.split_once('|') {
            if tail.starts_with("^(?!")
                && !head.is_empty()
                && head.chars().all(|c| c.is_alphanumeric() || c == '_')
            {
                return Ok(Self::Either(
                    Box::new(Self::parse(head, false, sensitive, cache)?),
                    Box::new(Self::parse(tail, true, sensitive, cache)?),
                ));
            }
        }
        // A single anchored negative prefix assertion can be evaluated as
        // two regular languages, without a backtracking regex engine.
        if let Some(rest) = text
            .strip_prefix("^(?!")
            .or_else(|| text.strip_prefix("(?!"))
        {
            let mut depth = 1;
            let mut escaped = false;
            let mut class = false;
            for (i, ch) in rest.char_indices() {
                if escaped {
                    escaped = false;
                    continue;
                }
                match ch {
                    '\\' => escaped = true,
                    '[' => class = true,
                    ']' => class = false,
                    '(' if !class => depth += 1,
                    ')' if !class => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    let prefix =
                        RegexBuilder::new(&format!(r"\A(?:{})", context::expand_tail(&rest[..i])))
                            .case_insensitive(!sensitive)
                            .size_limit(1024 * 1024)
                            .dfa_size_limit(16384)
                            .build()
                            .map_err(|_| "unsupported regex")?;
                    return Ok(Self::Unless(
                        Arc::new(prefix),
                        Box::new(Self::parse(&rest[i + 1..], true, sensitive, cache)?),
                    ));
                }
            }
        }
        let key = (text.to_owned(), sensitive);
        if let Some(r) = cache.get(&key) {
            return Ok(Self::Regex(r.clone()));
        }
        let regex = RegexBuilder::new(&format!(r"\A(?:{text})\z"))
            .case_insensitive(!sensitive)
            .size_limit(4 * 1024 * 1024)
            .dfa_size_limit(16384)
            .build()
            .map_err(|_| "unsupported regex")?;
        let r = Arc::new(regex);
        cache.insert(key, r.clone());
        Ok(Self::Regex(r))
    }
    fn matches(&self, s: &str, lower: Option<&str>) -> bool {
        match self {
            Self::Any => true,
            Self::Literal(expected, true) => s == expected,
            Self::Literal(expected, false) => match lower {
                Some(v) => v == expected,
                None if s.is_ascii() => s.eq_ignore_ascii_case(expected),
                None => s.to_lowercase() == *expected,
            },
            Self::Regex(r) => {
                // A split clitic already has a canonical apostrophe for
                // literal tests. Regex guards (e.g. a capitalized holiday)
                // must see the same spelling. Preserve case, explicit
                // typography tests, intact words and original byte ranges.
                r.is_match(s)
                    || matches!(
                        lower,
                        Some("n't" | "'s" | "'m" | "'re" | "'ll" | "'ve" | "'d")
                    ) && s.contains('’')
                        && r.as_str().contains('\'')
                        && !r.as_str().contains('’')
                        && r.is_match(&s.replace('’', "'"))
            }
            Self::Unless(prefix, main) => !prefix.is_match(s) && main.matches(s, lower),
            Self::Either(a, b) => a.matches(s, lower) || b.matches(s, lower),
        }
    }
}

fn yes(node: Element, attr: &str) -> bool {
    node.attribute(attr) == Some("yes")
}
fn elements<'a>(n: Element<'a>) -> impl Iterator<Item = Element<'a>> {
    n.children().filter(|e| e.is_element())
}

mod context;
pub(crate) mod disambiguation;
mod filters;
mod starts;
use context::ContextRegex;
use filters::Filter;
type Capture = Option<std::ops::Range<usize>>;

struct Predicate {
    word: Test,
    tag: Test,
    chunk: Test,
    anchor: bool,
    reference: Option<(usize, String, bool, bool, bool)>,
    inflected: bool,
    lexical_context: bool,
    negate: bool,
    negate_tag: bool,
    exception: bool,
    space: Option<bool>,
    exceptions: Vec<(isize, Predicate)>,
}

impl Predicate {
    fn uses_chunks(&self) -> bool {
        !matches!(self.chunk, Test::Any) || self.exceptions.iter().any(|(_, p)| p.uses_chunks())
    }
    fn parse(n: Element, case: bool, cache: &mut Cache) -> Result<Self> {
        for a in n.attributes() {
            match a.name() {
                "postag" | "postag_regexp" | "regexp" | "negate" | "negate_pos" | "inflected"
                | "case_sensitive" | "spacebefore" | "scope" | "min" | "max" | "skip" | "chunk"
                | "chunk_re" => {}
                _ => return Err("token attribute"),
            }
        }
        let case = n.attribute("case_sensitive").map_or(case, |s| s == "yes");
        let mut exceptions = vec![];
        let mut text = String::new();
        let mut reference = None;
        for child in n.children() {
            if child.is_text() {
                text.push_str(child.text().unwrap());
            }
            if !child.is_element() {
                continue;
            }
            if child.has_tag_name("match")
                && child.attributes().all(|a| {
                    matches!(
                        (a.name(), a.value()),
                        ("no", _) | ("case_conversion", "startupper") | ("postag", "VB")
                    )
                })
                && reference.is_none()
                && text.trim().is_empty()
                && (!yes(n, "regexp") || yes(n, "inflected"))
            {
                reference = Some((
                    child
                        .attribute("no")
                        .and_then(|s| s.parse().ok())
                        .ok_or("token reference")?,
                    child.has_attribute("case_conversion"),
                    child.has_attribute("postag"),
                ));
                continue;
            }
            if !child.has_tag_name("exception") {
                return Err("token reference");
            }
            let scope = match child.attribute("scope") {
                Some("next") => 1,
                Some("previous") => -1,
                None | Some("current") => 0,
                _ => return Err("exception scope"),
            };
            exceptions.push((scope, Self::parse(child, case, cache)?));
        }
        let pos = n.attribute("postag").unwrap_or_default();
        let chunk = match (n.attribute("chunk"), n.attribute("chunk_re")) {
            (None, Some(re)) => Test::parse(re, true, true, cache)?,
            (Some("MayMissingYO"), None) => Test::Literal("MayMissingYO".into(), true),
            (Some(_), Some(_)) => return Err("chunk"),
            (Some(label), None)
                if label == "O"
                    || label.split_once('-').is_some_and(|(p, s)| {
                        matches!(p, "B" | "I" | "E")
                            && matches!(
                                s,
                                "NP-singular"
                                    | "NP-plural"
                                    | "VP"
                                    | "ADJP"
                                    | "ADVP"
                                    | "SBAR"
                                    | "PP"
                                    | "PRT"
                            )
                    }) =>
            {
                Test::Literal(label.into(), true)
            }
            (Some(_), None) => return Err("chunk"),
            _ => Test::Any,
        };
        Ok(Self {
            reference: reference
                .map(|(i, upper, verb)| (i, text.trim().to_owned(), case, upper, verb)),
            exception: n.has_tag_name("exception"),
            word: Test::parse(text.trim(), yes(n, "regexp"), case, cache)?,
            tag: Test::parse(pos, yes(n, "postag_regexp"), true, cache)?,
            anchor: pos.contains("SENT_START") && !yes(n, "negate_pos"),
            chunk,
            inflected: yes(n, "inflected"),
            lexical_context: false,
            negate: yes(n, "negate"),
            negate_tag: yes(n, "negate_pos"),
            space: n.attribute("spacebefore").map(|s| s == "yes"),
            exceptions,
        })
    }

    fn matches(&self, tokens: &[Token], i: usize, path: &[Capture], raw: bool) -> bool {
        let Some(t) = tokens.get(i) else { return false };
        if t.raw.is_empty() && !self.anchor || self.space.is_some_and(|s| s != t.space) {
            return false;
        }
        let readings = if raw {
            t.original_readings()
        } else {
            &t.readings
        };
        let word = if let Some((index, suffix, case, upper, verb)) = &self.reference {
            let Some(Some(range)) = path.get(*index) else {
                return false;
            };
            let source = &tokens[range.start];
            let equal = |base: &str| {
                let mut expected = format!("{base}{suffix}");
                if *upper {
                    expected = title(&expected)
                }
                if self.inflected {
                    readings.iter().any(|r| r.lemma == expected)
                } else if *case || *upper {
                    t.raw == expected
                } else {
                    t.lower == expected.to_lowercase()
                }
            };
            if *verb {
                source
                    .readings
                    .iter()
                    .any(|r| r.pos.starts_with("VB") && equal(&r.lemma))
            } else {
                equal(source.raw)
            }
        } else if self.lexical_context && self.inflected && !readings.is_empty() {
            // Context rules inspect individual interpretations. Do not
            // join the lemma of a noun to the tag of a homonymous verb,
            // or treat the surface of an inflection as another lemma.
            readings.iter().any(|r| {
                self.word.matches(&r.lemma, None)
                    && (self.negate || self.negate_tag || self.tag.matches(&r.pos, None))
            })
        } else {
            self.word.matches(t.raw, Some(&t.lower))
                || self.inflected && readings.iter().any(|r| self.word.matches(&r.lemma, None))
        };
        if word == self.negate {
            return false;
        }
        if !matches!(self.tag, Test::Any) {
            // A negated exception is an ambiguity guard: another possible
            // reading is sufficient to exempt the token, e.g. noun/verb.
            let tagged = if self.exception && self.negate_tag && !readings.is_empty() {
                readings.iter().all(|r| self.tag.matches(&r.pos, None))
            } else {
                readings.iter().any(|r| self.tag.matches(&r.pos, None))
                    || (readings.is_empty() && self.tag.matches("UNKNOWN", None))
                    || t.last && self.tag.matches("SENT_END", None)
            };
            if tagged == self.negate_tag {
                return false;
            }
        }
        if !matches!(self.chunk, Test::Any) && !t.chunks.iter().any(|c| self.chunk.matches(c, None))
        {
            return false;
        }
        !self.exceptions.iter().any(|(delta, p)| {
            if *delta == 1 && t.last || *delta == -1 && t.raw.is_empty() {
                return false;
            }
            // With skip, the adjacent word is still the first neighbour.
            // Further intervening words are checked while extending the gap.
            i.checked_add_signed(*delta)
                .is_some_and(|j| p.matches(tokens, j, path, raw))
        })
    }
}

struct Part {
    tests: Vec<Predicate>,
    all: bool,
    min: usize,
    max: usize,
    skip: usize,
}

impl Part {
    fn accepts(&self, ts: &[Token], index: usize, path: &[Capture], raw: bool) -> bool {
        let test = |p: &Predicate| p.matches(ts, index, path, raw);
        if self.all {
            self.tests.iter().all(test)
        } else {
            self.tests.iter().any(test)
        }
    }
}

struct Unify {
    positions: Vec<usize>,
    features: Vec<Vec<Test>>,
    negate: bool,
}

impl Unify {
    // Each feature mask represents the equivalence classes for ONE reading.
    // Intersect whole tuples, never mix gender from one analysis with case
    // from another. Deduplication keeps ambiguity bounded.
    fn agrees(
        &self,
        ts: &[Token],
        path: &[Capture],
        raw: bool,
        budget: &mut usize,
    ) -> Result<bool> {
        Ok(!self.shared(ts, path, raw, budget)?.is_empty() != self.negate)
    }

    fn masks(&self, pos: &str) -> Vec<u64> {
        self.features
            .iter()
            .map(|feature| {
                feature.iter().enumerate().fold(0u64, |bits, (i, t)| {
                    bits | (u64::from(t.matches(pos, None)) << i)
                })
            })
            .collect()
    }

    fn shared(
        &self,
        ts: &[Token],
        path: &[Capture],
        raw: bool,
        budget: &mut usize,
    ) -> Result<Vec<Vec<u64>>> {
        let mut shared: Vec<Vec<u64>> = vec![];
        let mut seen = false;
        for &i in &self.positions {
            let Some(range) = &path[i] else { continue };
            for tok in &ts[range.clone()] {
                let mut next = vec![];
                for r in if raw {
                    tok.original_readings()
                } else {
                    &tok.readings
                } {
                    let masks = self.masks(&r.pos);
                    if masks.contains(&0) {
                        continue;
                    }
                    if !seen {
                        next.push(masks);
                        continue;
                    }
                    for prev in &shared {
                        spend(budget)?;
                        let cross: Vec<_> = prev.iter().zip(&masks).map(|(a, b)| a & b).collect();
                        if !cross.contains(&0) && !next.contains(&cross) {
                            next.push(cross)
                        }
                    }
                }
                if next.is_empty() {
                    return Ok(vec![]);
                }
                shared = next;
                seen = true;
            }
        }
        Ok(shared)
    }
}

fn spend(budget: &mut usize) -> Result<()> {
    *budget = budget.checked_sub(1).ok_or("pattern work limit")?;
    Ok(())
}

#[derive(Default)]
struct Pattern {
    parts: Vec<Part>,
    mark: std::ops::Range<usize>,
    raw: bool,
    unify: Vec<Unify>,
    // Folded, disjunctive keys for a mandatory leading word regex.
    // The full expression remains the only positive matching test.
    start_keys: Option<Box<str>>,
}
impl Pattern {
    fn parse(n: Element, cache: &mut Cache) -> Result<Self> {
        if n.attributes()
            .any(|a| !matches!(a.name(), "raw_pos" | "case_sensitive"))
        {
            return Err("pattern attribute");
        }
        let mut result = Self {
            raw: yes(n, "raw_pos"),
            ..Default::default()
        };
        result.append(n, yes(n, "case_sensitive"), cache, None)?;
        if result.parts.is_empty() || result.parts.len() > 64 {
            return Err("pattern length");
        }
        result.start_keys = starts::keys(&result.parts[0]);
        if result.mark.is_empty() {
            result.mark = 0..result.parts.len()
        }
        // A negated left context holds at a sentence boundary where
        // there is no preceding word. Do not widen marker predicates.
        if result.mark.start > 0 && result.parts[0].max == 1 {
            for p in &mut result.parts[0].tests {
                if p.negate && matches!(p.tag, Test::Any) && p.reference.is_none() {
                    p.anchor = true;
                }
            }
        }
        Ok(result)
    }

    fn append(
        &mut self,
        n: Element,
        case: bool,
        cache: &mut Cache,
        group: Option<usize>,
    ) -> Result<()> {
        for child in elements(n) {
            match child.tag_name().name() {
                "example" => continue,
                "marker" => {
                    let start = self.parts.len();
                    self.append(child, case, cache, group)?;
                    if !self.mark.is_empty() || start == self.parts.len() {
                        return Err("invalid marker");
                    }
                    self.mark = start..self.parts.len();
                    continue;
                }
                "unify" if group.is_none() => {
                    let mut features = vec![];
                    for f in elements(child).filter(|f| f.has_tag_name("feature")) {
                        let id = f.attribute("id").ok_or("unification feature")?;
                        let def = n
                            .document()
                            .descendants()
                            .find(|d| {
                                d.has_tag_name("unification") && d.attribute("feature") == Some(id)
                            })
                            .ok_or("unification definition")?;
                        let mut feature = vec![];
                        for eq in elements(def) {
                            let tag = elements(eq).next().ok_or("unification tag")?;
                            if !eq.has_tag_name("equivalence")
                                || elements(eq).count() != 1
                                || !tag.has_tag_name("token")
                                || tag
                                    .attributes()
                                    .any(|a| !matches!(a.name(), "postag" | "postag_regexp"))
                                || elements(tag).next().is_some()
                            {
                                return Err("unification tag");
                            }
                            feature.push(Test::parse(
                                tag.attribute("postag").ok_or("unification tag")?,
                                yes(tag, "postag_regexp"),
                                true,
                                cache,
                            )?)
                        }
                        if feature.is_empty() || feature.len() > 64 {
                            return Err("unification size");
                        }
                        features.push(feature);
                    }
                    if features.is_empty() {
                        return Err("unification feature");
                    }
                    let i = self.unify.len();
                    self.unify.push(Unify {
                        features,
                        positions: vec![],
                        negate: yes(child, "negate"),
                    });
                    self.append(child, case, cache, Some(i))?;
                    continue;
                }
                "feature" if group.is_some() => continue,
                "unify-ignore" if group.is_some() => {
                    self.append(child, case, cache, None)?;
                    continue;
                }
                _ => {}
            }
            let mut optional_branch = false;
            let tests = match child.tag_name().name() {
                "token" => vec![Predicate::parse(child, case, cache)?],
                "and" | "or" => elements(child)
                    .map(|e| {
                        if child.has_tag_name("or") && e.attribute("min") == Some("0") {
                            optional_branch = true
                        } else if e.has_attribute("min") {
                            return Err("nested pattern");
                        }
                        if !e.has_tag_name("token")
                            || ["max", "skip"].iter().any(|a| e.has_attribute(*a))
                        {
                            return Err("nested pattern");
                        }
                        Predicate::parse(e, case, cache)
                    })
                    .collect::<Result<Vec<_>>>()?,
                _ => return Err("pattern element"),
            };
            let count = |attr, default| match child.attribute(attr) {
                Some("-1") if attr != "min" => Ok(usize::MAX),
                Some(s) => s.parse().map_err(|_| "repetition"),
                None => Ok(default),
            };
            let min = count("min", usize::from(!optional_branch))?;
            let (max, skip) = (count("max", min.max(1))?, count("skip", 0)?);
            if max == 0 || max < min || tests.is_empty() {
                return Err("repetition");
            }
            if let Some(i) = group {
                self.unify[i].positions.push(self.parts.len())
            }
            self.parts.push(Part {
                tests,
                all: child.has_tag_name("and"),
                min,
                max,
                skip,
            });
        }
        Ok(())
    }

    fn find(
        &self,
        tokens: &[Token],
        start: usize,
        budget: &mut usize,
    ) -> Result<Option<Vec<Capture>>> {
        let mut path = Vec::new();
        Ok(self
            .extend(tokens, start, &mut path, budget)?
            .then_some(path))
    }

    fn extend(
        &self,
        ts: &[Token],
        at: usize,
        path: &mut Vec<Capture>,
        budget: &mut usize,
    ) -> Result<bool> {
        self.extend_from(ts, at, path, budget, false)
    }

    // Only the immutable POS index can prove the first token. Even for
    // that token the work charge, repetitions and all captures must stay
    // identical to an exhaustive search at the original position.
    fn extend_from(
        &self,
        ts: &[Token],
        at: usize,
        path: &mut Vec<Capture>,
        budget: &mut usize,
        first_proven: bool,
    ) -> Result<bool> {
        spend(budget)?;
        let Some(part) = self.parts.get(path.len()) else {
            for group in &self.unify {
                if !group.agrees(ts, path, self.raw, budget)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        };
        debug_assert!(!first_proven || (path.is_empty() && at < ts.len() && part.max > 0));
        let mut end = at + usize::from(first_proven);
        while end < ts.len() && end - at < part.max && (end == at || !ts[end - 1].last) {
            if end > at {
                spend(budget)?
            }
            if !part.accepts(ts, end, path, self.raw) {
                break;
            }
            end += 1;
        }
        for len in (part.min..=end - at).rev() {
            let last = at + len;
            path.push((len != 0).then_some(at..last));
            let skip = if len == 0 { 0 } else { part.skip };
            for next in last..=last.saturating_add(skip).min(ts.len()) {
                if next > at
                    && ts[next - 1].last
                    && path.len() != self.parts.len()
                    && self.parts[path.len()..].iter().any(|p| p.min > 0)
                {
                    break;
                }
                if next > last {
                    if ts[next - 1].last {
                        break;
                    }
                    let mut blocked = false;
                    for (scope, exception) in part.tests.iter().flat_map(|p| &p.exceptions) {
                        if *scope != 1 {
                            continue;
                        }
                        // Every skipped token is a barrier. At the far
                        // endpoint, however, an ambiguous verb/noun may
                        // still satisfy the next token as a noun.
                        if exception.matches(ts, next - 1, path, self.raw) {
                            blocked = true;
                            break;
                        }
                        if !exception.matches(ts, next, path, self.raw) {
                            continue;
                        }
                        let readings = if self.raw {
                            ts[next].original_readings()
                        } else {
                            &ts[next].readings
                        };
                        if matches!(exception.tag, Test::Any)
                            || readings.iter().all(|r| {
                                exception.tag.matches(&r.pos, None) != exception.negate_tag
                            })
                        {
                            blocked = true;
                            break;
                        }
                    }
                    if blocked {
                        break;
                    }
                }
                if self.extend(ts, next, path, budget)? {
                    return Ok(true);
                }
            }
            path.pop();
        }
        Ok(false)
    }

    fn span(&self, path: &[Capture], ts: &[Token]) -> Option<(usize, usize)> {
        let mut indexes = path[self.mark.clone()]
            .iter()
            .flatten()
            .cloned()
            .flatten()
            .filter(|&i| !ts[i].raw.is_empty());
        let first = indexes.next()?;
        Some((first, indexes.next_back().unwrap_or(first)))
    }
}

enum Piece {
    Text(String),
    Ref(usize, String, Option<(ContextRegex, String)>, bool),
    Inflect(usize, Regex, Option<String>, String, Option<String>),
    Suggest(Vec<Piece>, bool),
}

impl Piece {
    fn needs_expansion(&self, len: usize) -> bool {
        match self {
            Self::Text(_) => false,
            Self::Ref(i, ..) | Self::Inflect(i, ..) => *i >= len,
            Self::Suggest(p, _) => p.iter().any(|piece| piece.needs_expansion(len)),
        }
    }
}

fn template(n: Element) -> Result<Vec<Piece>> {
    let mut result = vec![];
    for c in n.children() {
        if c.is_text() {
            let mut s = c.text().unwrap();
            while let Some((before, after)) = s.split_once('\\') {
                if !before.is_empty() {
                    result.push(Piece::Text(before.into()));
                }
                let digits = after.bytes().take_while(|b| b.is_ascii_digit()).count();
                let index = after[..digits]
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| i.checked_sub(1))
                    .ok_or("legacy backreference")?;
                result.push(Piece::Ref(index, String::new(), None, false));
                s = &after[digits..];
            }
            result.push(Piece::Text(s.into()));
        } else if c.has_tag_name("suggestion") {
            result.push(Piece::Suggest(template(c)?, yes(c, "suppress_misspelled")));
        } else if c.has_tag_name("match") {
            for a in c.attributes() {
                if !matches!(
                    a.name(),
                    "no" | "case_conversion"
                        | "regexp_match"
                        | "regexp_replace"
                        | "postag"
                        | "postag_regexp"
                        | "postag_replace"
                        | "include_skipped"
                        | "setpos"
                ) {
                    return Err("match transformation");
                }
            }
            let index = c
                .attribute("no")
                .and_then(|i| i.parse::<usize>().ok())
                .and_then(|i| i.checked_sub(1))
                .ok_or("match number")?;
            let conv = c.attribute("case_conversion").unwrap_or_default();
            if !matches!(
                conv,
                "" | "startupper"
                    | "startlower"
                    | "allupper"
                    | "alllower"
                    | "firstupper"
                    | "preserve"
            ) {
                return Err("case conversion");
            }
            let include = match c.attribute("include_skipped") {
                None | Some("none") => false,
                Some("all") => true,
                _ => return Err("include skipped"),
            };
            if let Some(tag) = c.attribute("postag") {
                if include || c.has_attribute("regexp_match") {
                    return Err("combined transformation");
                }
                let pattern = if yes(c, "postag_regexp") {
                    tag.to_string()
                } else {
                    regex::escape(tag)
                };
                let re =
                    Regex::new(&format!(r"\A(?:{pattern})\z")).map_err(|_| "synthesis regex")?;
                result.push(Piece::Inflect(
                    index,
                    re,
                    c.attribute("postag_replace").map(String::from),
                    conv.into(),
                    match c.text().map(str::trim).filter(|s| !s.is_empty()) {
                        Some(lemma) => Some(lemma.to_owned()),
                        None if yes(c, "setpos") => return Err("target lemma"),
                        None => None,
                    },
                ));
                continue;
            }
            let replace = if let Some(re) = c.attribute("regexp_match") {
                Some((
                    ContextRegex::compile(re.strip_prefix("(?)").unwrap_or(re), true)
                        .ok_or("replacement regex")?,
                    c.attribute("regexp_replace").unwrap_or("").into(),
                ))
            } else {
                None
            };
            result.push(Piece::Ref(index, conv.into(), replace, include));
        } else if c.is_element() {
            return Err("message element");
        }
    }
    Ok(result)
}

fn convert(word: &str, conv: &str) -> String {
    match conv {
        "startupper" => title(word),
        "firstupper" => title(&word.to_lowercase()),
        "allupper" => word.to_uppercase(),
        "alllower" => word.to_lowercase(),
        "startlower" => {
            let mut chars = word.chars();
            chars
                .next()
                .map(|c| c.to_lowercase().to_string() + chars.as_str())
                .unwrap_or_default()
        }
        _ => word.to_string(),
    }
}
fn spelled(speller: &Speller, s: &str) -> bool {
    s.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphabetic()))
        .all(|w| w.is_empty() || speller.accepts(w))
}
fn render(
    parts: &[Piece],
    tokens: &[Token],
    path: &[Capture],
    out: &mut Vec<String>,
    quotes: (&str, &str),
    lex: &Lexicon,
    speller: &Speller,
    text: &str,
) -> Option<Vec<String>> {
    let mut variants = vec![String::new()];
    for (position, part) in parts.iter().enumerate() {
        match part {
            Piece::Text(text) => {
                for s in &mut variants {
                    s.push_str(text);
                }
            }
            Piece::Ref(index, conv, replace, include) => {
                if let Some(Some(range)) = path.get(*index) {
                    let end = tokens[range.end - 1].end;
                    let mut word = text[tokens[range.start].start..end].to_string();
                    if let Some((re, sub)) = replace {
                        word = re.replace(&word, sub);
                    }
                    word = convert(&word, conv);
                    if *include {
                        if let Some(next) = path[index + 1..]
                            .iter()
                            .flatten()
                            .next()
                            .filter(|n| n.start > range.end)
                        {
                            word.push_str(&text[end..tokens[next.start - 1].end]);
                        }
                    }
                    for s in &mut variants {
                        s.push_str(&word);
                    }
                } else if matches!(parts.get(position+1), Some(Piece::Text(s)) if s.starts_with(' '))
                {
                    // When an optional slot is empty, join its separators.
                    // Do not normalize spaces in captured user text.
                    for s in &mut variants {
                        if s.ends_with(' ') {
                            s.pop();
                        }
                    }
                }
            }
            Piece::Inflect(index, tag, replace, conv, lemma) => {
                let token = &tokens[path.get(*index)?.as_ref()?.start];
                let mut forms = std::collections::BTreeSet::new();
                for reading in &token.readings {
                    if let Some(sub) = replace {
                        if !tag.is_match(&reading.pos) {
                            continue;
                        }
                        let target = tag.replace(&reading.pos, sub);
                        let re = Regex::new(&format!(r"\A(?:{target})\z")).ok()?;
                        forms.extend(lex.generate(lemma.as_ref().unwrap_or(&reading.lemma), |p| {
                            re.is_match(p)
                        }));
                    } else {
                        forms.extend(lex.generate(lemma.as_ref().unwrap_or(&reading.lemma), |p| {
                            tag.is_match(p)
                        }));
                    }
                }
                if forms.is_empty() || forms.len() * variants.len() > 64 {
                    return None;
                }
                variants = variants
                    .into_iter()
                    .flat_map(|v| {
                        forms
                            .iter()
                            .map(move |f| format!("{v}{}", convert(f, conv)))
                    })
                    .collect();
            }
            Piece::Suggest(nested, suppress) => {
                let mut sub = render(nested, tokens, path, out, quotes, lex, speller, text)?;
                if *suppress {
                    sub.retain(|s| spelled(speller, s));
                    if sub.is_empty() {
                        return None;
                    }
                }
                let quoted = sub
                    .iter()
                    .map(|v| format!("{}{}{}", quotes.0, v, quotes.1))
                    .collect::<Vec<_>>()
                    .join(", ");
                for s in &mut variants {
                    s.push_str(&quoted);
                }
                out.extend(sub);
            }
        }
    }
    Some(
        variants
            .into_iter()
            .map(|s| {
                if s.trim().is_empty() {
                    s
                } else {
                    s.trim().to_owned()
                }
            })
            .collect(),
    )
}

struct Rule {
    id: String,
    picky: bool,
    category: String,
    name: String,
    pattern: Pattern,
    exceptions: Vec<Arc<Pattern>>,
    message: Vec<Piece>,
    suggestions: Vec<(Vec<Piece>, bool)>,
    check_spelling: bool,
    filter: Option<Filter>,
    text_pattern: Option<(ContextRegex, usize)>,
    preserve: bool,
}

impl Rule {
    // Four legacy templates in the pinned English archive number the
    // final plain backreference one past the last slot. Never drop that
    // word from the correction. Do not infer this for local XML or for
    // variable-width/repeated captures.
    fn legacy_tail(&mut self) {
        let len = self.pattern.parts.len();
        if len < 2
            || self.pattern.parts.iter().any(|part| part.max != 1)
            || self.pattern.parts[len - 1].min != 1
        {
            return;
        }
        for (pieces, _) in &mut self.suggestions {
            if let Some(Piece::Ref(index, conv, None, false)) = pieces
                .iter_mut()
                .rev()
                .find(|p| !matches!(p, Piece::Text(s) if s.trim().is_empty()))
            {
                if *index == len && conv.is_empty() {
                    *index -= 1;
                }
            }
        }
    }

    fn uses_chunks(&self) -> bool {
        let chunks = |p: &Pattern| {
            p.parts
                .iter()
                .flat_map(|p| &p.tests)
                .any(Predicate::uses_chunks)
        };
        chunks(&self.pattern) || self.exceptions.iter().any(|p| chunks(p))
    }
    fn parse(
        n: Element,
        id: &str,
        cache: &mut Cache,
        anti: &mut HashMap<usize, Arc<Pattern>>,
    ) -> Result<Self> {
        let category = n
            .ancestors()
            .find(|e| e.has_tag_name("category"))
            .ok_or("category")?;
        let mut exceptions = vec![];
        let mut check_spelling =
            elements(n).any(|e| e.has_tag_name("message") && yes(e, "suppress_misspelled"));
        let mut filter = None;
        let mut text_pattern = None;
        for parent in n
            .ancestors()
            .take_while(|e| e.has_tag_name("rule") || e.has_tag_name("rulegroup"))
        {
            for c in elements(parent) {
                match c.tag_name().name() {
                    "antipattern" => {
                        let key = c.range().start;
                        if let Some(p) = anti.get(&key) {
                            exceptions.push(p.clone());
                        } else {
                            let p = Arc::new(Pattern::parse(c, cache)?);
                            anti.insert(key, p.clone());
                            exceptions.push(p);
                        }
                    }
                    "filter"
                        if c.attribute("class").is_some_and(|s| {
                            s.ends_with("SuppressMisspelledSuggestionsFilter")
                        }) && c.attribute("args") == Some("suppressMatch:true") =>
                    {
                        check_spelling = true
                    }
                    "pattern" | "message" | "suggestion" | "short" | "example" | "url" | "rule" => {
                    }
                    "filter" if filter.is_none() => filter = Some(Filter::parse(c)?),
                    "regexp" if text_pattern.is_none() => {
                        if c.attributes()
                            .any(|a| !matches!(a.name(), "mark" | "case_sensitive" | "type"))
                            || !matches!(c.attribute("type"), None | Some("exact"))
                        {
                            return Err("text regexp options");
                        }
                        let mark = c
                            .attribute("mark")
                            .unwrap_or("0")
                            .parse()
                            .map_err(|_| "mark")?;
                        let re = ContextRegex::compile(
                            c.text().ok_or("text regexp")?,
                            yes(c, "case_sensitive"),
                        )
                        .ok_or("text regexp syntax")?;
                        if !re.valid_mark(mark) {
                            return Err("text regexp range");
                        }
                        text_pattern = Some((re, mark));
                    }
                    _ => return Err("rule element"),
                }
            }
        }
        let pattern = if text_pattern.is_some() {
            if !exceptions.is_empty()
                || filter
                    .as_ref()
                    .is_some_and(|f| !matches!(f, Filter::RegexAnti(_)))
                || elements(n).any(|e| e.has_tag_name("pattern"))
            {
                return Err("text regexp context");
            }
            Pattern::default()
        } else {
            Pattern::parse(
                elements(n)
                    .find(|e| e.has_tag_name("pattern"))
                    .ok_or("pattern")?,
                cache,
            )?
        };
        let message = template(
            elements(n)
                .find(|e| e.has_tag_name("message"))
                .ok_or("message")?,
        )?;
        let mut suggestions = vec![];
        for s in elements(n).filter(|e| e.has_tag_name("suggestion")) {
            suggestions.push((template(s)?, yes(s, "suppress_misspelled")));
        }
        Ok(Self {
            id: id.into(),
            // A group ID may include both regular and optional rows.
            // Filtering by ID after matching could mask a regular repair.
            picky: n.ancestors().any(|e| {
                e.attribute("tags")
                    .is_some_and(|tags| tags.split([',', ' ']).any(|tag| tag.trim() == "picky"))
            }),
            category: category.attribute("id").unwrap_or_default().into(),
            name: category.attribute("name").unwrap_or_default().into(),
            pattern,
            exceptions,
            message,
            suggestions,
            check_spelling,
            filter,
            text_pattern,
            preserve: n
                .descendants()
                .any(|c| c.attribute("case_conversion") == Some("preserve")),
        })
    }

    fn finding(
        &self,
        text: &str,
        tokens: &[Token],
        path: &[Capture],
        mut span: std::ops::Range<usize>,
        lex: &Lexicon,
        speller: &Speller,
        reference_day: Option<i32>,
    ) -> Option<Finding> {
        let quotes = if lex.lang == Language::Russian {
            ("«", "»")
        } else {
            ("“", "”")
        };
        let mut suggestions = vec![];
        // Some grammars number references after expanding a bounded
        // repeat to optional slots. Other templates refer to the entire
        // repeated phrase as one capture. Only expand unambiguous cases.
        let expanded;
        let render_path = if self.text_pattern.is_none()
            && self
                .message
                .iter()
                .chain(self.suggestions.iter().flat_map(|(p, _)| p))
                .any(|piece| piece.needs_expansion(path.len()))
        {
            expanded = self
                .pattern
                .parts
                .iter()
                .zip(path)
                .flat_map(|(part, range)| {
                    let width = if part.max <= 64 { part.max } else { 1 };
                    (0..width).map(move |i| {
                        range.as_ref().and_then(|r| {
                            (r.start + i < r.end).then_some(r.start + i..r.start + i + 1)
                        })
                    })
                })
                .collect::<Vec<_>>();
            &expanded[..]
        } else {
            path
        };
        let mut msg = render(
            &self.message,
            tokens,
            render_path,
            &mut suggestions,
            quotes,
            lex,
            speller,
            text,
        )?
        .join(", ");
        for (template, suppress) in &self.suggestions {
            let mut values = render(
                template,
                tokens,
                render_path,
                &mut suggestions,
                quotes,
                lex,
                speller,
                text,
            )?;
            if *suppress {
                values.retain(|s| spelled(speller, s));
                if values.is_empty() && self.suggestions.len() == 1 && suggestions.is_empty() {
                    return None;
                }
            }
            suggestions.extend(values);
        }
        if self.check_spelling && suggestions.iter().any(|s| !spelled(speller, s)) {
            return None;
        }
        if let Some(filter) = &self.filter {
            filter.apply(
                text,
                tokens,
                path,
                lex,
                speller,
                &mut span,
                &mut msg,
                &mut suggestions,
                reference_day,
            )?
        }
        if self.text_pattern.is_some() && lex.lang == Language::English {
            // Do not treat a currency symbol as an SI unit. The currency
            // rule has its own exclusions for ranges and adjacent prices.
            if self.id == "UNIT_SPACE" && text[span.clone()].ends_with(['€', '¥', '฿']) {
                return None;
            }
            if self.id == "MULTIPLICATION_SIGN" {
                let expr = &text[span.clone()];
                let trimmed = expr.trim_end_matches(['.', ',']);
                let suffix = &expr[trimmed.len()..];
                if !suffix.is_empty() && suggestions.iter().all(|s| s.ends_with(suffix)) {
                    span.end -= suffix.len();
                    for s in &mut suggestions {
                        s.truncate(s.len() - suffix.len())
                    }
                }
            }
        }
        // A comma attaches to the preceding word, not to its following
        // space. Replacing just the word would leave "word , but".
        if text[..span.start].ends_with(' ')
            && suggestions.iter().any(|s| s.starts_with([',', ';', ':']))
        {
            span.start -= 1;
            for value in &mut suggestions {
                if !value.starts_with([',', ';', ':', ' ']) {
                    value.insert(0, ' ')
                }
            }
        }
        if !self.preserve && text[span.clone()].starts_with(char::is_uppercase) {
            for s in &mut suggestions {
                *s = title(s)
            }
        }
        Some(Finding::new(
            span,
            &self.id,
            &self.category,
            &self.name,
            &msg,
            suggestions,
        ))
    }
}

pub struct Grammar {
    rules: Vec<Rule>,
    reference_day: Option<i32>,
    pub coverage: Coverage,
}

impl Grammar {
    /// Pin the calendar of this instance, for reproducible evaluation or
    /// proofreading a historical document. The default is today's UTC date.
    pub fn set_reference_date(&mut self, y: i32, m: i32, d: i32) -> io::Result<()> {
        self.reference_day = Some(
            filters::day_number(y, m, d)
                .ok_or_else(|| io::Error::other("invalid Gregorian date"))?,
        );
        Ok(())
    }

    /// For diagnostics, compile one XML rule in its original document.
    /// Keep its category, group exclusions, feature definitions and clock.
    pub fn isolate(&self, node: roxmltree::Node<'_, '_>) -> io::Result<Self> {
        if !node.has_tag_name("rule")
            || matches!(
                node.ancestors().find_map(|e| e.attribute("default")),
                Some("off" | "temp_off")
            )
        {
            return Err(io::Error::other("expected an active rule"));
        }
        let id = node
            .ancestors()
            .find_map(|e| e.attribute("id"))
            .ok_or_else(|| io::Error::other("rule ID required"))?;
        let mut rule = Rule::parse(node, id, &mut Cache::new(), &mut HashMap::new())
            .map_err(io::Error::other)?;
        rule.legacy_tail();
        let coverage = Coverage {
            total: 1,
            compiled: 1,
            heuristic_chunks: usize::from(rule.uses_chunks()),
            ..Default::default()
        };
        Ok(Self {
            rules: vec![rule],
            reference_day: self.reference_day,
            coverage,
        })
    }

    /// Imported LT rules report exclusions; a new local extension is stricter:
    /// reject the whole file rather than silently shipping a partial rule.
    pub fn extend(&mut self, xml: &str) -> io::Result<()> {
        let extra = Self::parse(xml)?;
        if extra.coverage.total == 0 || !extra.coverage.exclusions.is_empty() {
            return Err(io::Error::other(format!(
                "empty or unsupported local XML: {:?}",
                extra.coverage.exclusions
            )));
        }
        let ids: HashSet<_> = self.rules.iter().map(|r| r.id.as_str()).collect();
        for rule in &extra.rules {
            if rule.text_pattern.is_none() {
                let slots = rule
                    .pattern
                    .parts
                    .iter()
                    .map(|p| if p.max <= 64 { p.max } else { 1 })
                    .sum();
                if rule
                    .message
                    .iter()
                    .chain(rule.suggestions.iter().flat_map(|(s, _)| s))
                    .any(|piece| piece.needs_expansion(slots))
                {
                    return Err(io::Error::other("invalid local capture reference"));
                }
            }
        }
        if extra
            .rules
            .iter()
            .any(|r| r.id.is_empty() || ids.contains(r.id.as_str()))
        {
            return Err(io::Error::other("empty or conflicting local rule ID"));
        }
        self.coverage.total += extra.coverage.total;
        self.coverage.compiled += extra.coverage.compiled;
        self.coverage.heuristic_chunks += extra.coverage.heuristic_chunks;
        self.coverage.off += extra.coverage.off;
        self.rules.extend(extra.rules);
        Ok(())
    }

    pub(crate) fn imported(xml: &str) -> io::Result<Self> {
        let mut grammar = Self::parse(xml)?;
        grammar.rules.iter_mut().for_each(Rule::legacy_tail);
        Ok(grammar)
    }

    /// Parse trusted XML with internal entities. No file/network resolver.
    pub fn parse(xml: &str) -> io::Result<Self> {
        let doc = Document::parse_with_options(
            xml,
            ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            },
        )
        .map_err(io::Error::other)?;
        let mut cache = Cache::new();
        let mut anti = HashMap::new();
        let mut coverage = Coverage::default();
        let mut rules = vec![];
        for n in doc.descendants().filter(|e| e.has_tag_name("rule")) {
            coverage.total += 1;
            if matches!(
                n.ancestors().find_map(|e| e.attribute("default")),
                Some("off" | "temp_off")
            ) {
                coverage.off += 1;
                continue;
            }
            let id = n
                .ancestors()
                .find_map(|e| e.attribute("id"))
                .unwrap_or_default();
            match Rule::parse(n, id, &mut cache, &mut anti) {
                Ok(rule) => {
                    if rule.uses_chunks() {
                        coverage.heuristic_chunks += 1
                    }
                    rules.push(rule);
                    coverage.compiled += 1;
                }
                Err(reason) => {
                    *coverage.unsupported.entry(reason.into()).or_default() += 1;
                    coverage
                        .exclusions
                        .push(format!("{}:{id}:{reason}", coverage.total));
                }
            }
        }
        Ok(Self {
            rules,
            coverage,
            reference_day: None,
        })
    }

    pub(crate) fn check(
        &self,
        text: &str,
        tokens: &[Token],
        speller: &Speller,
        lex: &Lexicon,
        level: crate::CheckLevel,
        disabled: &HashSet<&str>,
        personal: &HashSet<String>,
        out: &mut Vec<Finding>,
    ) -> Result<()> {
        let mut budget = 30_000_000usize;
        let reference_day = self.reference_day.or_else(filters::today);
        let mut starts: HashMap<&str, Vec<usize>> = HashMap::new();
        let all: Vec<_> = (0..tokens.len()).collect();
        let mut repeated = starts::Starts::new(tokens);
        let mut pos = starts::PosIndex::default();
        // Reuse only allocation capacity across attempts. Captures and
        // exceptions have separate paths, both reset before every probe.
        let mut path = Vec::new();
        let mut hit = Vec::new();
        for (i, t) in tokens.iter().enumerate() {
            starts.entry(&t.lower).or_default().push(i);
        }
        for rule in &self.rules {
            if (rule.picky && level == crate::CheckLevel::Default)
                || disabled.contains(rule.id.as_str())
            {
                continue;
            }
            if let Some((regex, mark)) = &rule.text_pattern {
                for captures in regex.captures_iter(text) {
                    let Some(m) = captures.get(*mark).filter(|m| !m.is_empty()) else {
                        continue;
                    };
                    let mut groups = Vec::new();
                    let mut path = Vec::new();
                    for group in captures.iter().skip(1) {
                        path.push(group.map(|g| {
                            let i = groups.len();
                            groups.push(Token::capture(g.as_str(), g.start(), g.end()));
                            i..i + 1
                        }));
                    }
                    if let Some(f) =
                        rule.finding(text, &groups, &path, m.range(), lex, speller, reference_day)
                    {
                        out.push(f)
                    }
                    if out.len() > 5000 {
                        return Err("match limit");
                    }
                }
                continue;
            }
            let mut indices: Option<&[usize]> = None;
            let part = &rule.pattern.parts[0];
            if part.min > 0 && part.tests.len() == 1 {
                let p = &part.tests[0];
                if !p.inflected && !p.negate && p.reference.is_none() {
                    if let Test::Literal(literal, false) = &p.word {
                        let Some(found) = starts.get(literal.as_str()) else {
                            continue;
                        };
                        indices = Some(found);
                    }
                }
            }
            let (indices, first_proven) = if let Some(found) = indices {
                (found, false)
            } else if let Some(found) = pos.starts(&rule.pattern, tokens, &mut budget)? {
                (found, true)
            } else {
                (
                    repeated
                        .sparse(&rule.pattern, tokens, &mut budget)?
                        .unwrap_or(&all),
                    false,
                )
            };
            'candidate: for &i in indices {
                path.clear();
                if !rule
                    .pattern
                    .extend_from(tokens, i, &mut path, &mut budget, first_proven)?
                {
                    continue;
                }
                let Some((a, b)) = rule.pattern.span(&path, tokens) else {
                    continue;
                };
                // Personal spellings are per call. Do not suppress
                // unrelated grammar diagnostics around a known name.
                if !personal.is_empty()
                    && matches!(rule.filter, Some(Filter::Multiword { .. }))
                    && tokens[a..=b]
                        .iter()
                        .any(|t| personal.contains(t.raw) || personal.contains(&t.lower))
                {
                    continue;
                }
                // Exclusions can constrain the subject or object outside
                // the marker. Compare them to the whole matched pattern.
                let context_start = path.iter().flatten().next().map_or(a, |r| r.start);
                let context_end = path.iter().flatten().next_back().map_or(b, |r| r.end - 1);
                if lex.lang == Language::English
                    && crate::tokens::distinct_roles(&rule.id, tokens, a, b)
                {
                    continue;
                }
                if a == b
                    && lex.lang == Language::English
                    && crate::tokens::unrelated_predicate(
                        &rule.id,
                        tokens,
                        a,
                        context_start,
                        context_end,
                    )
                {
                    continue;
                }
                for anti in &rule.exceptions {
                    let start = if anti.parts.iter().any(|p| p.skip > 0 || p.max > 1) {
                        tokens[..=context_start]
                            .iter()
                            .rposition(|t| t.raw.is_empty())
                            .unwrap_or(0)
                    } else {
                        context_start.saturating_sub(anti.parts.len())
                    };
                    for j in start..=context_end {
                        hit.clear();
                        if anti.extend(tokens, j, &mut hit, &mut budget)? {
                            if anti.span(&hit, tokens).is_some_and(|(left, right)| {
                                left <= context_end && right >= context_start
                            }) {
                                continue 'candidate;
                            }
                        }
                    }
                }
                if let Some(f) = rule.finding(
                    text,
                    tokens,
                    &path,
                    tokens[a].start..tokens[b].end,
                    lex,
                    speller,
                    reference_day,
                ) {
                    // An adverb between negation and an attributive
                    // adjective falls outside a simple JJ+NN exclusion.
                    // Do not turn a confirmed possessive into a clause.
                    if a == b
                        && lex.lang == Language::English
                        && tokens[a].lower == "its"
                        && !f.replacements.is_empty()
                        && f.replacements.iter().all(|s| {
                            s.value.eq_ignore_ascii_case("it's")
                                || s.value.eq_ignore_ascii_case("it’s")
                        })
                        && crate::tokens::negated_attribute(tokens, a)
                    {
                        continue;
                    }
                    out.push(f)
                }
                if out.len() > 5000 {
                    return Err("match limit");
                }
            }
        }
        Ok(())
    }
}
