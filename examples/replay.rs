//! Evaluate the rule's own annotated examples. This is not a differential
//! test: the reference engine may itself suppress some of these diagnostics.
use languagerule::{Checker, Language, Lexicon};
use roxmltree::{Document, ParsingOptions};
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    path::Path,
    sync::Arc,
    time::Instant,
};

fn main() {
    let audit = env::args().any(|a| a == "--audit");
    let strict = env::args().any(|a| a == "--strict");
    let isolate = env::args().any(|a| a == "--isolate");
    if isolate {
        println!("mode: isolated XML rows with native checks");
    }
    let mut selected = env::args().find_map(|s| {
        s.strip_prefix("--rows=").map(|rows| {
            rows.split(',')
                .map(|x| x.to_string())
                .collect::<HashSet<_>>()
        })
    });
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&root);
    for language in [Language::Russian, Language::English] {
        let start = Instant::now();
        let mut lexicon = Lexicon::load(root, language).unwrap();
        if env::args().any(|s| s == "--context") {
            let file = root
                .join("languages")
                .join(language.code())
                .join("disambiguation.xml");
            lexicon = lexicon
                .with_disambiguation(&fs::read_to_string(file).unwrap())
                .unwrap();
            println!("{} with local disambiguation", language.code());
        }
        let mut engine = Checker::load(root, Arc::new(lexicon)).unwrap();
        if let Some(date) = env::args().find_map(|s| s.strip_prefix("--as-of=").map(String::from)) {
            let fields: Vec<_> = date
                .split('-')
                .map(|s| s.parse::<i32>().expect("--as-of=YYYY-MM-DD"))
                .collect();
            assert_eq!(fields.len(), 3, "--as-of=YYYY-MM-DD");
            engine
                .grammar
                .set_reference_date(fields[0], fields[1], fields[2])
                .unwrap();
            println!("{} calendar={date}", language.code());
        }
        let xml = fs::read_to_string(root.join(language.code()).join("grammar.xml")).unwrap();
        let document = Document::parse_with_options(
            &xml,
            ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            },
        )
        .unwrap();
        let mut positives = 0;
        let mut hits = 0;
        let mut spans = 0;
        let mut negatives = 0;
        let mut extras = 0;
        let (mut triggers, mut triggered, mut corrected, mut suggestions) = (0, 0, 0, 0);
        let (mut other_id, mut other_correction) = (0, 0);
        let (mut repaired, mut first_choice, mut flagged_negative) = (0, 0, 0);
        let mut competing = HashMap::<(&str, String), usize>::new();
        let conflicts = env::args().any(|a| a == "--conflicts");
        let mut issues = HashMap::<&str, (usize, usize, usize)>::new();
        let mut durations = vec![];
        let disabled = HashSet::from(["MissingYO"]);
        let personal = HashSet::new();
        let mut distinct = HashSet::new();
        let mut matched = HashSet::new();
        let cold = start.elapsed();
        for (index, rule) in document
            .descendants()
            .filter(|n| n.has_tag_name("rule"))
            .enumerate()
        {
            let id = rule.ancestors().find_map(|n| n.attribute("id")).unwrap();
            let key = format!("{}:{}", language.code(), index + 1);
            if selected.as_mut().is_some_and(|s| !s.remove(&key)) {
                continue;
            }
            if matches!(
                rule.ancestors().find_map(|n| n.attribute("default")),
                Some("off" | "temp_off")
            ) || disabled.contains(id)
            {
                continue;
            }
            let mut outcomes = String::new();
            if isolate {
                engine.grammar = engine.grammar.isolate(rule).unwrap();
            }
            for example in rule.children().filter(|n| n.has_tag_name("example")) {
                let mut text = String::new();
                let mut marker = None;
                for part in example.children() {
                    if part.is_text() {
                        text.push_str(part.text().unwrap());
                    }
                    if part.has_tag_name("marker") {
                        let offset = text.encode_utf16().count();
                        for t in part.descendants().filter(|n| n.is_text()) {
                            text.push_str(t.text().unwrap());
                        }
                        marker = Some((offset, text.encode_utf16().count() - offset));
                    }
                }
                let before = Instant::now();
                let results = engine
                    .check(&text, &disabled, &personal)
                    .expect("check failed");
                durations.push(before.elapsed().as_micros());
                let same = results.iter().filter(|m| m.rule.id == id);
                if example.attribute("type") == Some("triggers_error") {
                    triggers += 1;
                    let hit = same.count() > 0;
                    triggered += usize::from(hit);
                    outcomes.push(if hit { 'T' } else { 't' });
                } else if example.has_attribute("correction")
                    || example.attribute("type") == Some("incorrect")
                {
                    positives += 1;
                    distinct.insert(index);
                    let found = same.clone().next().is_some();
                    if found {
                        hits += 1;
                        matched.insert(index);
                    }
                    let exact = same
                        .into_iter()
                        .find(|m| Some((m.offset, m.length)) == marker);
                    if exact.is_some() {
                        spans += 1;
                    } else {
                        issues.entry(id).or_default().0 += 1;
                        if conflicts {
                            if let Some((a, n)) = marker {
                                for m in &results {
                                    if m.offset < a + n && a < m.offset + m.length {
                                        *competing.entry((id, m.rule.id.clone())).or_default() += 1;
                                    }
                                }
                            }
                        }
                        if let Some(other) = results
                            .iter()
                            .find(|m| m.rule.id != id && Some((m.offset, m.length)) == marker)
                        {
                            other_id += 1;
                            if let Some(expected) =
                                example.attribute("correction").filter(|s| !s.is_empty())
                            {
                                other_correction += usize::from(
                                    other
                                        .replacements
                                        .iter()
                                        .any(|r| expected.split('|').any(|e| e == r.value)),
                                );
                            }
                        }
                    }
                    let mut outcome = if exact.is_some() {
                        'Y'
                    } else if found {
                        'B'
                    } else {
                        'M'
                    };
                    if let Some(expected) =
                        example.attribute("correction").filter(|s| !s.is_empty())
                    {
                        suggestions += 1;
                        // Compare complete edited sentences, not just the
                        // spelling or width of an individual replacement.
                        if let Some((a, n)) = marker {
                            let original: Vec<_> = text.encode_utf16().collect();
                            let targets: Vec<_> = expected
                                .split('|')
                                .map(|s| corrected_text(&original, a, n, s))
                                .collect();
                            let rank = results
                                .iter()
                                .filter(|m| m.offset <= a + n && a <= m.offset + m.length)
                                .filter_map(|m| {
                                    m.replacements.iter().position(|v| {
                                        targets.contains(&corrected_text(
                                            &original, m.offset, m.length, &v.value,
                                        ))
                                    })
                                })
                                .min();
                            repaired += usize::from(rank.is_some());
                            first_choice += usize::from(rank == Some(0));
                        }
                        if exact.is_some_and(|m| {
                            m.replacements
                                .iter()
                                .any(|r| expected.split('|').any(|e| e == r.value))
                        }) {
                            corrected += 1;
                            outcome = 'C';
                        } else if exact.is_some() {
                            outcome = 'R';
                            issues.entry(id).or_default().2 += 1;
                        }
                    }
                    outcomes.push(outcome);
                } else {
                    negatives += 1;
                    flagged_negative += usize::from(!results.is_empty());
                    let extra = same.count() > 0;
                    outcomes.push(if extra { 'F' } else { 'N' });
                    if extra {
                        extras += 1;
                        issues.entry(id).or_default().1 += 1;
                    }
                }
                if strict {
                    assert!(
                        matches!(outcomes.as_bytes().last(), Some(b'C' | b'Y' | b'N' | b'T')),
                        "row {key} {id} example {}: {}",
                        outcomes.len(),
                        outcomes.chars().last().unwrap()
                    );
                }
            }
            assert!(!strict || !outcomes.is_empty(), "no examples: {key}");
            if audit {
                println!("case {key} {id} {outcomes}")
            }
        }
        durations.sort_unstable();
        let count = durations.len();
        if count == 0 {
            continue;
        }
        println!("{} cold={cold:?} n={count} p50={}us p95={}us rule_rows_with_id_hit={}/{} positive_id={hits}/{positives} positive_id_marker={spans}/{positives} negative_id={extras}/{negatives}",
                 language.code(),durations[count/2],durations[count*95/100],matched.len(),distinct.len());
        println!("{} exact_with_expected_alternative={corrected}/{suggestions} triggers_error_id={triggered}/{triggers}",language.code());
        println!(
            "{} same_span_other_id={other_id} including_expected_alternative={other_correction}",
            language.code()
        );
        println!("{} sentence_repaired={repaired}/{suggestions} first_choice={first_choice} negative_any_id={flagged_negative}/{negatives}",language.code());
        if conflicts {
            let mut rows: Vec<_> = competing.into_iter().collect();
            rows.sort_by_key(|((id, winner), n)| (std::cmp::Reverse(*n), *id, winner.clone()));
            for ((id, winner), n) in rows {
                println!("overlap {} {id} {winner} {n}", language.code());
            }
        }
        if env::args().any(|a| a == "--details") {
            let mut rows: Vec<_> = issues.into_iter().collect();
            rows.sort_by_key(|(id, (miss, extra, wrong))| {
                (std::cmp::Reverse(miss + extra + wrong), *id)
            });
            for (id, (miss, extra, wrong)) in rows {
                println!(
                    "{} {id} miss_or_span={miss} extra={extra} wrong_replacement={wrong}",
                    language.code()
                );
            }
        }
    }
    if let Some(s) = selected {
        assert!(s.is_empty(), "unknown rows: {s:?}")
    }
}

fn corrected_text(source: &[u16], offset: usize, length: usize, value: &str) -> Vec<u16> {
    let mut result = source[..offset].to_vec();
    result.extend(value.encode_utf16());
    result.extend_from_slice(&source[offset + length..]);
    result
}
