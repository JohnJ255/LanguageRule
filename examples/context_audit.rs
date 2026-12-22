//! Audit a trusted, DTD-free context XML document from stdin, not a pack.
//! Output is one JSON object. Row numbers and per-row example numbers are
//! one-based. Cases contain only diagnostic indices and reasons, never text.
//! Native means the tokenizer's own context, with no pack XML loaded. In the
//! seeded pass only the marked token starts with the declared readings.
use languagerule::{try_tokenize, ContextRules, Language, Lexicon, Reading, Token};
use roxmltree::{Document, Node};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    env,
    io::{self, Read},
    ops::Range,
    path::Path,
};

#[derive(Default, Serialize)]
struct Ambiguous {
    total: usize,
    input_unknown: usize,
    output_unknown: usize,
    aligned: usize,
    dictionary_input_exact: usize,
    native_unknown: usize,
    input_exact: usize,
    already_exact: usize,
    real_evaluated: usize,
    real_exact: usize,
    real_changed_exact: usize,
    combined_evaluated: usize,
    combined_exact: usize,
    seeded_evaluated: usize,
    seeded_exact: usize,
}

#[derive(Default, Serialize)]
struct Untouched {
    total: usize,
    evaluated: usize,
    unchanged: usize,
    changed: usize,
}

#[derive(Serialize)]
struct Case {
    row: usize,
    example: usize,
    reasons: Vec<&'static str>,
}

#[derive(Default, Serialize)]
struct Report {
    lang: &'static str,
    rows: usize,
    compiled: usize,
    rejected: usize,
    compile_errors: BTreeMap<String, Vec<usize>>,
    full_compiled: bool,
    full_len: usize,
    full_error: Option<String>,
    examples: usize,
    ambiguous: Ambiguous,
    untouched: Untouched,
    other: usize,
    cases: Vec<Case>,
}

// Rebuild the enclosing elements from their original byte ranges. Retain
// metadata, unification definitions and shared antipatterns in source order;
// omit sibling rules and groups, not their parent's restrictions.
fn isolate(xml: &str, row: Node) -> String {
    let mut fragment = xml[row.range()].to_owned();
    let mut target = row;
    while let Some(parent) = target.parent_element() {
        let first = parent.first_element_child().unwrap();
        let last = parent.last_element_child().unwrap();
        let mut outer = xml[parent.range().start..first.range().start].to_owned();
        for child in parent.children().filter(Node::is_element) {
            if child == target {
                outer.push_str(&fragment);
            } else if !child.has_tag_name("rule") && !child.has_tag_name("rulegroup") {
                outer.push_str(&xml[child.range()]);
            }
        }
        outer.push_str(&xml[last.range().end..parent.range().end]);
        fragment = outer;
        target = parent;
    }
    fragment
}

fn cause(error: io::Error) -> String {
    let msg = error.to_string();
    let line = msg.lines().next().unwrap_or("context compilation error");
    // The compiler can prefix a reason with an ID and a group-local index.
    line.split_once(": ")
        .map_or(line, |(_, reason)| reason)
        .to_owned()
}

type Result<T> = std::result::Result<T, &'static str>;

fn sample(example: Node) -> Result<(String, Option<Range<usize>>)> {
    let mut text = String::new();
    let mut marker = None;
    for part in example.children() {
        if part.is_text() {
            text.push_str(part.text().unwrap_or_default());
        } else if part.has_tag_name("marker")
            && marker.is_none()
            && !part.children().any(|n| n.is_element())
        {
            let start = text.len();
            for piece in part.children().filter(Node::is_text) {
                text.push_str(piece.text().unwrap_or_default());
            }
            marker = Some(start..text.len());
        } else if part.is_element() {
            return Err("unsupported example structure");
        }
    }
    if text.trim().is_empty() {
        return Err("empty example");
    }
    Ok((text, marker))
}

// x[x] denotes an unknown word. A bare lemma, chunk notation or an
// incomplete pair must not accidentally compare equal to an empty set.
fn form(value: Option<&str>, surface: &str) -> Result<Vec<Reading>> {
    let (word, list) = value
        .and_then(|s| s.strip_suffix(']'))
        .and_then(|s| s.split_once('['))
        .ok_or("missing or malformed form")?;
    if word != surface || word.is_empty() {
        return Err("form surface differs from marker");
    }
    if list == word {
        return Ok(vec![]);
    }
    list.split(',')
        .map(|item| {
            if item.starts_with('<') {
                return Err("non-lexical form annotation");
            }
            let (lemma, pos) = item.split_once('/').ok_or("missing POS in form")?;
            if lemma.is_empty() || pos.is_empty() || pos.contains('/') {
                return Err("malformed lexical pair");
            }
            Ok(Reading {
                lemma: lemma.to_owned(),
                pos: pos.to_owned(),
            })
        })
        .collect()
}

fn same(a: &[Reading], b: &[Reading]) -> bool {
    // Order is immaterial; lemma case, full tags and multiplicity are not.
    fn pairs(rs: &[Reading]) -> Vec<(&str, &str)> {
        let mut keys: Vec<_> = rs
            .iter()
            .map(|r| (r.lemma.as_str(), r.pos.as_str()))
            .collect();
        keys.sort_unstable();
        keys
    }
    a.len() == b.len() && pairs(a) == pairs(b)
}

// Do not leave a previous private original_readings snapshot on the
// modified token: a raw_pos condition must see the seeded input too.
fn seed(token: &mut Token, readings: Vec<Reading>) {
    let old = std::mem::take(token);
    token.raw = old.raw;
    token.lower = old.lower;
    token.start = old.start;
    token.end = old.end;
    token.space = old.space;
    token.first = old.first;
    token.last = old.last;
    token.chunks = old.chunks;
    token.ignore_spelling = old.ignore_spelling;
    token.readings = readings;
}

fn evaluate(
    report: &mut Report,
    engine: Option<&ContextRules>,
    combined: Option<&ContextRules>,
    lex: &Lexicon,
    example: Node,
    reasons: &mut Vec<&'static str>,
) -> Result<()> {
    let untouched = match example.attribute("type") {
        Some("ambiguous") => {
            report.ambiguous.total += 1;
            false
        }
        Some("untouched") => {
            report.untouched.total += 1;
            true
        }
        _ => {
            report.other += 1;
            return Err("unsupported example type");
        }
    };
    let (text, marker) = sample(example)?;
    let mut tokens = try_tokenize(lex, &text)?;
    if tokens.is_empty() {
        return Err("no tokens");
    }
    if untouched {
        let engine = engine.ok_or("uncompiled row")?;
        let before: Vec<_> = tokens
            .iter()
            .map(|t| (t.readings.clone(), t.ignore_spelling))
            .collect();
        engine.apply(lex, &mut tokens)?;
        report.untouched.evaluated += 1;
        // Some negatives have no marker, others span several words. Check
        // the entire example so a change on the wrong token also fails.
        if tokens
            .iter()
            .zip(before)
            .all(|(t, (rs, ignored))| t.ignore_spelling == ignored && same(&t.readings, &rs))
        {
            report.untouched.unchanged += 1;
        } else {
            report.untouched.changed += 1;
            reasons.push("untouched changed");
        }
        return Ok(());
    }

    let marker = marker.ok_or("missing marker")?;
    let stats = &mut report.ambiguous;
    let input = form(example.attribute("inputform"), &text[marker.clone()])?;
    let output = form(example.attribute("outputform"), &text[marker.clone()])?;
    stats.input_unknown += usize::from(input.is_empty());
    stats.output_unknown += usize::from(output.is_empty());
    let index = tokens
        .iter()
        .position(|t| t.start == marker.start && t.end == marker.end)
        .ok_or("marker not aligned to one token")?;
    stats.aligned += 1;
    let t = &tokens[index];
    stats.dictionary_input_exact += usize::from(same(&lex.analyze(t.raw), &input));
    stats.native_unknown += usize::from(t.readings.is_empty());
    if same(&t.readings, &input) {
        stats.input_exact += 1;
    } else {
        reasons.push("input mismatch");
    }
    let already = same(&t.readings, &output);
    stats.already_exact += usize::from(already);

    // Unlike isolated replay this runs the whole ordered document once.
    // Other rows may legitimately change a later annotation, so keep a
    // separate metric. No seeded readings enter this path.
    if let Some(all) = combined {
        let mut full = try_tokenize(lex, &text)?;
        all.apply(lex, &mut full)?;
        stats.combined_evaluated += 1;
        if same(&full[index].readings, &output) {
            stats.combined_exact += 1;
        } else {
            reasons.push("combined output mismatch");
        }
    }
    let engine = engine.ok_or("uncompiled row")?;
    let mut seeded = try_tokenize(lex, &text)?;
    seed(&mut seeded[index], input);
    for (ts, forced) in [(&mut tokens, false), (&mut seeded, true)] {
        if let Err(reason) = engine.apply(lex, ts) {
            reasons.push(if forced {
                "seeded apply error"
            } else {
                "native apply error"
            });
            reasons.push(reason);
            continue;
        }
        let matches = same(&ts[index].readings, &output);
        if forced {
            stats.seeded_evaluated += 1;
            stats.seeded_exact += usize::from(matches);
            if !matches {
                reasons.push("seeded output mismatch");
            }
        } else {
            stats.real_evaluated += 1;
            stats.real_exact += usize::from(matches);
            stats.real_changed_exact += usize::from(matches && !already);
            if !matches {
                reasons.push("native output mismatch");
            }
        }
    }
    Ok(())
}

fn audit(xml: &str, lang: Language, lex: &Lexicon) -> io::Result<Report> {
    let doc = Document::parse(xml).map_err(|_| io::Error::other("expected DTD-free XML"))?;
    let root = doc.root_element();
    if !root.has_tag_name("rules") || root.attribute("lang").is_some_and(|s| s != lang.code()) {
        return Err(io::Error::other("unexpected root or language"));
    }
    let mut report = Report {
        lang: lang.code(),
        ..Report::default()
    };
    let combined = match ContextRules::parse(xml) {
        Ok(all) => {
            report.full_compiled = true;
            report.full_len = all.len();
            Some(all)
        }
        Err(e) => {
            report.full_error = Some(cause(e));
            None
        }
    };
    for row in root.descendants().filter(|n| n.has_tag_name("rule")) {
        report.rows += 1;
        let parsed = match ContextRules::parse(&isolate(xml, row)) {
            Ok(rule) if rule.len() == 1 => {
                report.compiled += 1;
                Some(rule)
            }
            result => {
                let cause = result
                    .err()
                    .map(cause)
                    .unwrap_or_else(|| "expected one compiled row".to_owned());
                report
                    .compile_errors
                    .entry(cause)
                    .or_default()
                    .push(report.rows);
                report.rejected += 1;
                None
            }
        };
        for (index, example) in row
            .children()
            .filter(|n| n.has_tag_name("example"))
            .enumerate()
        {
            report.examples += 1;
            let mut reasons = vec![];
            if let Err(reason) = evaluate(
                &mut report,
                parsed.as_ref(),
                combined.as_ref(),
                lex,
                example,
                &mut reasons,
            ) {
                reasons.push(reason);
            }
            if !reasons.is_empty() {
                report.cases.push(Case {
                    row: report.rows,
                    example: index + 1,
                    reasons,
                });
            }
        }
    }
    Ok(report)
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let lang = match args.as_slice() {
        [s] if s == "ru" => Language::Russian,
        [s] if s == "en" => Language::English,
        _ => return Err(io::Error::other("usage: context_audit ru|en")),
    };
    let mut xml = String::new();
    io::stdin().read_to_string(&mut xml)?;
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), lang)?;
    let report = audit(&xml, lang, &lex)?;
    serde_json::to_writer(io::stdout().lock(), &report)?;
    println!();
    Ok(())
}
