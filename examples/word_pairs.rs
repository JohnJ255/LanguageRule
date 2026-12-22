//! A standalone, aggregate-only experiment. No network, no server hooks.
//! Read one JSON configuration, then the verified public TSV stream on stdin.
//! Never emit sentence text, contributor information, or a trained model.
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};

#[derive(Deserialize)]
struct Config {
    code: String,
    pairs: Vec<[String; 2]>,
    // Each pair: deliberately damaged sentence, intended sentence.
    probes: Vec<[String; 2]>,
    controls: Vec<String>,
    expected: usize,
}

type Vocabulary<'a> = HashMap<&'a str, Vec<(u16, usize)>>;
type Counts = [u32; 2];
type Index = Vec<(u64, Counts)>;

fn vocabulary(pairs: &[[String; 2]]) -> Vocabulary<'_> {
    let mut words = Vocabulary::new();
    for (i, pair) in pairs.iter().enumerate() {
        assert!(
            pair[0] < pair[1] && (i == 0 || pairs[i - 1] < *pair),
            "sort and deduplicate pairs first"
        );
        for (side, w) in pair.iter().enumerate() {
            assert!(w.chars().all(char::is_lowercase) && !w.is_empty());
            words
                .entry(w.as_str())
                .or_default()
                .push((u16::try_from(i).unwrap(), side));
        }
    }
    words
}

// Stable, non-cryptographic fingerprints, not a persistent file format.
// A hash collision could conflate contexts. No automatic edits.
fn mix(mut state: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        state = (state ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
    state
}
const START: u64 = 0xcbf29ce484222325;

fn sentence_key(text: &str) -> u64 {
    let mut h = START;
    for word in text
        .split(|c: char| !c.is_alphabetic())
        .filter(|s| !s.is_empty())
    {
        h = mix(mix(h, word.as_bytes()), &[0]);
    }
    h
}

#[derive(Clone, Copy)]
struct Slot {
    pair: u16,
    side: usize,
    keys: [Option<u64>; 5],
}

fn slots(text: &str, vocab: &Vocabulary<'_>, mut visit: impl FnMut(Slot)) {
    // Punctuation, digits, line breaks and hyphens are context boundaries.
    // Don't turn a component of a hyphenation or contraction into a target.
    let raw: Vec<_> = text.split_ascii_whitespace().collect();
    let clean = |w: &str| w.chars().all(char::is_alphabetic);
    let trimmed: Vec<_> = raw
        .iter()
        .map(|w| {
            w.trim_matches(|c: char| {
                matches!(
                    c,
                    '.' | ',' | '!' | '?' | ';' | ':' | '"' | '«' | '»' | '(' | ')'
                )
            })
        })
        .collect();
    for (i, &word) in trimmed.iter().enumerate() {
        if !word.starts_with(char::is_lowercase) {
            continue;
        }
        let Some(links) = vocab.get(word) else {
            continue;
        };
        let mut neighbors = [const { None }; 4];
        for (j, direction) in [-1isize, 1].into_iter().enumerate() {
            let mut k = i;
            for depth in 0..2 {
                let Some(n) = k.checked_add_signed(direction).filter(|&n| n < raw.len()) else {
                    break;
                };
                let (left, right) = (n.min(k), n.max(k));
                if trimmed[n].is_empty()
                    || !clean(trimmed[n])
                    || !raw[left].ends_with(trimmed[left])
                    || !raw[right].starts_with(trimmed[right])
                {
                    break;
                }
                neighbors[j + 2 * depth] = Some(trimmed[n].to_lowercase());
                k = n;
            }
        }
        let [l, r, ll, rr] = neighbors.each_ref().map(|x| x.as_deref());
        // A word can be in several pairs. Count pair occurrences, not
        // distinct tokens; evidence for different alternatives stays separate.
        for &(pair, side) in links {
            let key = |kind: u8, a: &str, b: &str| {
                let h = mix(mix(START, &pair.to_le_bytes()), &[kind]);
                mix(mix(mix(h, a.as_bytes()), &[0]), b.as_bytes())
            };
            visit(Slot {
                pair,
                side,
                keys: [
                    l.map(|s| key(0, s, "")),
                    r.map(|s| key(1, s, "")),
                    ll.zip(l).map(|(a, b)| key(2, a, b)),
                    l.zip(r).map(|(a, b)| key(3, a, b)),
                    r.zip(rr).map(|(a, b)| key(4, a, b)),
                ],
            });
        }
    }
}

#[derive(Default, Clone)]
struct Observation {
    counts: Counts,
    trigram: bool,
}

fn train(counts: &mut HashMap<u64, Observation>, slot: Slot) {
    for (kind, key) in slot.keys.into_iter().enumerate() {
        let Some(k) = key else { continue };
        let observation = counts.entry(k).or_default();
        observation.counts[slot.side] += 1;
        observation.trigram |= kind >= 2;
    }
}

// Given distinct context keys, exact for prefer() in both directions.
// An exclusive 3+ context is a candidate in one direction and a veto
// in the other. Weak or two-sided bigrams have neither effect. Trigrams,
// even singletons, can still veto: keep their keys in three sorted arrays
// for left, right, or both observed.
#[derive(Default)]
struct Packed {
    positive: Vec<[u8; 9]>,
    guards: [Vec<u64>; 3],
    strict_positive_rows: usize,
}

impl Packed {
    fn insert(&mut self, key: u64, observation: Observation) {
        let Observation {
            counts: [a, b],
            trigram,
        } = observation;
        if (a >= 3 && b == 0) || (b >= 3 && a == 0) {
            let mut row = [0; 9];
            row[..8].copy_from_slice(&key.to_be_bytes());
            // preserve 3..4 vs 5+ (strict double-bigram condition)
            row[8] = u8::from(b > 0) | (u8::from(a.max(b) >= 5) << 1);
            self.positive.push(row);
            self.strict_positive_rows += usize::from(trigram || a.max(b) >= 5);
        } else if trigram {
            let mask = usize::from(a > 0) + 2 * usize::from(b > 0);
            self.guards[mask - 1].push(key);
        }
    }

    fn finish(&mut self) {
        self.positive.sort_unstable();
        self.positive.shrink_to_fit();
        for v in &mut self.guards {
            v.sort_unstable();
            v.shrink_to_fit();
        }
    }

    fn evidence(&self, slot: Slot) -> [Counts; 5] {
        let mut result = [[0, 0]; 5];
        for (kind, key) in slot.keys.into_iter().enumerate() {
            let Some(key) = key else { continue };
            let bytes = key.to_be_bytes();
            if let Ok(i) = self.positive.binary_search_by(|row| row[..8].cmp(&bytes)) {
                let flag = self.positive[i][8];
                result[kind][usize::from(flag & 1)] = if flag & 2 != 0 { 5 } else { 3 };
            }
        }
        // No positive context in either direction: there is nothing to veto.
        if result == [[0, 0]; 5] {
            return result;
        }
        for (kind, key) in slot.keys.into_iter().enumerate().skip(2) {
            let Some(key) = key else { continue };
            if result[kind] != [0, 0] {
                continue;
            }
            if let Some(i) = self
                .guards
                .iter()
                .position(|g| g.binary_search(&key).is_ok())
            {
                result[kind] = [[1, 0], [0, 1], [1, 1]][i];
            }
        }
        result
    }

    fn report(&self, all: usize, us: f64) -> serde_json::Value {
        let positive_bytes = self.positive.capacity() * std::mem::size_of::<[u8; 9]>();
        let guard_bytes =
            self.guards.iter().map(Vec::capacity).sum::<usize>() * std::mem::size_of::<u64>();
        let guards = self.guards.iter().map(Vec::len).sum::<usize>();
        json!({"bytes":positive_bytes+guard_bytes,"positive_bytes":positive_bytes,
          "guard_bytes":guard_bytes,"guard_rows":guards,"positive_rows":self.positive.len(),
          "strict_positive_rows":self.strict_positive_rows,
          "skipped_rows":all-guards-self.positive.len(),"us_per_sentence":us})
    }
}

fn compact(counts: HashMap<u64, Observation>) -> (Index, Packed) {
    let mut packed = Packed::default();
    let mut rows: Index = Vec::with_capacity(counts.len());
    for (key, observation) in counts {
        rows.push((key, observation.counts));
        packed.insert(key, observation);
    }
    packed.finish();
    rows.sort_unstable_by_key(|x| x.0);
    rows.shrink_to_fit();
    (rows, packed)
}

fn evidence(rows: &Index, slot: Slot) -> [Counts; 5] {
    slot.keys.map(|k| {
        k.and_then(|k| rows.binary_search_by_key(&k, |x| x.0).ok())
            .map_or([0, 0], |i| rows[i].1)
    })
}

// Both policies can abstain. No preference for the more common word
// without local evidence. A conflicting trigram blocks both policies.
fn prefer(counts: [Counts; 5], alternative: usize) -> [bool; 2] {
    let current = 1 - alternative;
    if counts[2..].iter().any(|c| c[current] > 0) {
        return [false; 2];
    }
    let exclusive = |c: &Counts| c[current] == 0 && c[alternative] >= 3;
    let conflict = counts[..2]
        .iter()
        .any(|c| c[current] >= 3 && c[alternative] == 0);
    if conflict {
        return [false; 2];
    }
    let both = counts[..2]
        .iter()
        .all(|c| exclusive(c) && c[alternative] >= 5);
    let strong = counts[2..].iter().any(exclusive) || both;
    [strong || counts[..2].iter().any(exclusive), strong]
}

#[derive(Default)]
struct Score {
    n: usize,
    restored: [usize; 2],
    false_alerts: [usize; 2],
}
impl Score {
    fn observe(&mut self, counts: [Counts; 5], clean: Slot) {
        let repairs = prefer(counts, clean.side);
        let alerts = prefer(counts, 1 - clean.side);
        self.n += 1;
        for i in 0..2 {
            self.restored[i] += usize::from(repairs[i]);
            self.false_alerts[i] += usize::from(alerts[i]);
        }
    }
    fn report(&self) -> serde_json::Value {
        json!({"n":self.n,"restored":self.restored,"alerts":self.false_alerts})
    }
}

// A high-recall pair must still earn its place on clean dev contexts.
// Require evidence on both sides, no dev alerts and >=10% recovery.
// Keep the stricter policy when both qualify; abstain on sparse pairs.
fn policy(sides: &[Score; 2]) -> Option<usize> {
    let n = sides[0].n + sides[1].n;
    if n < 100 || sides.iter().any(|s| s.n < 20) {
        return None;
    }
    [1, 0].into_iter().find(|&i| {
        sides.iter().all(|s| s.false_alerts[i] == 0)
            && sides[0].restored[i] + sides[1].restored[i] >= n.div_ceil(10)
    })
}

fn calibration(packed: &Packed, pairs: usize, dev: &[Slot], test: &[Slot]) -> serde_json::Value {
    let mut by_pair: Vec<[Score; 2]> = (0..pairs).map(|_| Default::default()).collect();
    for &s in dev {
        by_pair[usize::from(s.pair)][s.side].observe(packed.evidence(s), s);
    }
    let policies: Vec<_> = by_pair.iter().map(policy).collect();
    let mut baseline = Score::default();
    let (mut active, mut restored, mut alerts) = (0usize, 0usize, 0usize);
    for &s in test {
        let counts = packed.evidence(s);
        baseline.observe(counts, s);
        if let Some(i) = policies[usize::from(s.pair)] {
            active += 1;
            restored += usize::from(prefer(counts, s.side)[i]);
            alerts += usize::from(prefer(counts, 1 - s.side)[i]);
        }
    }
    let enabled = |i| policies.iter().filter(|&&p| p == Some(i)).count();
    json!({"dev_n":dev.len(),"loose_pairs":enabled(0),"strict_pairs":enabled(1),
        "disabled_pairs":pairs-enabled(0)-enabled(1),"test_baseline":baseline.report(),
        "active_test_slots":active,"restored":restored,"alerts":alerts})
}

fn main() {
    let input = io::stdin();
    let mut lines = input.lock().lines();
    let config: Config = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    let vocab = vocabulary(&config.pairs);
    let mut seen = HashSet::new();
    for text in config.probes.iter().flatten().chain(&config.controls) {
        seen.insert(sentence_key(&text.to_lowercase()));
    }
    let mut count = 0usize;
    let mut trained = 0usize;
    let mut counts = HashMap::new();
    let mut dev = Vec::new();
    let mut holdout = Vec::new();
    for line in lines {
        let line = line.unwrap();
        let mut columns = line.splitn(3, '\t');
        let _ = columns.next();
        assert_eq!(columns.next(), Some(config.code.as_str()));
        let text = columns.next().unwrap();
        count += 1;
        if text.len() > 1024 || text.contains(['@', '/', '<', '>']) {
            continue;
        }
        let mut keep = None;
        slots(text, &vocab, |slot| {
            let test = *keep.get_or_insert_with(|| {
                let h = sentence_key(&text.to_lowercase());
                if !seen.insert(h) {
                    return None;
                }
                // Preserve the original 80/20 training split exactly. Split
                // only the 20% holdout in half for the calibration experiment.
                if h % 5 != 0 {
                    trained += 1;
                }
                Some(h % 10)
            });
            match test {
                Some(0) => holdout.push(slot),
                Some(5) => dev.push(slot),
                Some(_) => train(&mut counts, slot),
                None => {}
            }
        });
    }
    assert_eq!(count, config.expected, "incomplete input");
    drop(seen);
    let (rows, packed) = compact(counts);
    let checked = |s: Slot| {
        let full = evidence(&rows, s);
        let reduced = packed.evidence(s);
        for side in 0..2 {
            assert_eq!(
                prefer(full, side),
                prefer(reduced, side),
                "packed index changed a decision"
            );
        }
        full
    };
    let mut external = Score::default();
    for &slot in dev.iter().chain(&holdout) {
        external.observe(checked(slot), slot);
    }
    let calibrated = calibration(&packed, config.pairs.len(), &dev, &holdout);
    let mut probes = Score::default();
    let mut successful = [Vec::new(), Vec::new()];
    for [bad, good] in &config.probes {
        let mut matched = 0;
        slots(good, &vocab, |slot| {
            let pair = &config.pairs[usize::from(slot.pair)];
            let word = &pair[slot.side];
            if good.match_indices(word).any(|(i, _)| {
                let mut copy = good.clone();
                copy.replace_range(i..i + word.len(), &pair[1 - slot.side]);
                copy == *bad
            }) {
                let counts = checked(slot);
                for (policy, yes) in prefer(counts, slot.side).into_iter().enumerate() {
                    if yes {
                        successful[policy].push(probes.n + 1);
                    }
                }
                probes.observe(counts, slot);
                matched += 1;
            }
        });
        assert_eq!(matched, 1, "invalid probe");
    }
    // Count the actual control sentences, not individual readings: a word
    // may occur twice or compete with multiple alternatives.
    let mut flagged = [Vec::new(), Vec::new()];
    for (id, text) in config.controls.iter().enumerate() {
        let mut flags = [false; 2];
        slots(text, &vocab, |slot| {
            let alerts = prefer(checked(slot), 1 - slot.side);
            for i in 0..2 {
                flags[i] |= alerts[i];
            }
        });
        for i in 0..2 {
            if flags[i] {
                flagged[i].push(id + 1);
            }
        }
    }
    // Include token scanning in timing; compute both policies on each lookup.
    let bench = config
        .probes
        .iter()
        .flatten()
        .chain(&config.controls)
        .collect::<Vec<_>>();
    let measure = |lookup: &dyn Fn(Slot) -> [Counts; 5]| {
        let begin = Instant::now();
        for _ in 0..1000 {
            for text in &bench {
                slots(black_box(text), &vocab, |s| {
                    black_box(prefer(lookup(s), 1 - s.side));
                });
            }
        }
        begin.elapsed().as_secs_f64() * 1000.0 / bench.len().max(1) as f64
    };
    let us = measure(&|s| evidence(&rows, s));
    let packed_us = measure(&|s| packed.evidence(s));
    let training_peak_kib = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines().find_map(|l| {
                l.strip_prefix("VmHWM:")?
                    .split_whitespace()
                    .next()?
                    .parse::<usize>()
                    .ok()
            })
        });
    println!(
        "{}",
        json!({"lang":config.code,"sentences":count,"train":trained,"pairs":config.pairs.len(),
        "rows":rows.len(),"index_bytes":rows.capacity()*std::mem::size_of::<(u64,Counts)>(),
        "packed":packed.report(rows.len(),packed_us),"calibration":calibrated,
        "external":external.report(),"probes":probes.report(),"training_peak_kib":training_peak_kib,
        "controls":config.controls.len(),"flagged_control_ids":flagged,
        "success_ids":successful,"us_per_sentence":us})
    );
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_report_includes_guards_and_skips_neutral_bigrams() {
        let mut input = HashMap::new();
        let slot = Slot {
            pair: 0,
            side: 0,
            keys: [Some(1), Some(2), Some(3), Some(4), None],
        };
        train(&mut input, slot);
        for _ in 0..2 {
            train(
                &mut input,
                Slot {
                    keys: [Some(1), None, Some(3), None, None],
                    ..slot
                },
            );
        }
        let (rows, packed) = compact(input);
        let report = packed.report(rows.len(), 0.0);
        assert_eq!(report["positive_rows"], 2);
        assert_eq!(report["strict_positive_rows"], 1);
        assert_eq!(report["guard_rows"], 1);
        assert_eq!(report["skipped_rows"], 1);
        assert_eq!(report["bytes"], 2 * 9 + 8);
    }

    #[test]
    fn every_context_class_preserves_both_directions_and_vetoes() {
        let levels = [0, 1, 2, 3, 4, 5, u32::MAX];
        for a in levels {
            for b in levels {
                if [a, b] == [0, 0] {
                    continue;
                }
                for kind in 0..5 {
                    let input = HashMap::from([
                        (
                            0,
                            Observation {
                                counts: [5, 0],
                                trigram: false,
                            },
                        ),
                        (
                            1,
                            Observation {
                                counts: [0, 5],
                                trigram: false,
                            },
                        ),
                        (
                            u64::MAX,
                            Observation {
                                counts: [a, b],
                                trigram: kind >= 2,
                            },
                        ),
                    ]);
                    let (rows, packed) = compact(input);
                    // Isolate a context, then try it as a veto or as the
                    // second bigram alongside either positive alternative.
                    for support in [None, Some(0), Some(1), Some(42)] {
                        let mut keys = [None; 5];
                        keys[usize::from(kind == 0)] = support;
                        keys[kind] = Some(u64::MAX);
                        let slot = Slot {
                            pair: 0,
                            side: 0,
                            keys,
                        };
                        for side in 0..2 {
                            assert_eq!(
                                prefer(evidence(&rows, slot), side),
                                prefer(packed.evidence(slot), side),
                                "kind {kind}, counts {a}/{b}, support {support:?}, side {side}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn calibration_abstains_when_sparse_or_unsafe_and_prefers_strict() {
        let mut sides = [
            Score {
                n: 80,
                restored: [12, 10],
                ..Score::default()
            },
            Score {
                n: 19,
                ..Score::default()
            },
        ];
        assert_eq!(policy(&sides), None);
        sides[0].n = 81;
        assert_eq!(policy(&sides), None);
        sides[0].n = 80;
        sides[1].n = 20;
        assert_eq!(policy(&sides), Some(1));
        sides[1].n = 21;
        assert_eq!(policy(&sides), Some(0));
        sides[1].false_alerts[0] = 1;
        assert_eq!(policy(&sides), None);
        sides[1].false_alerts[1] = 1;
        sides[0].restored[1] = 11;
        assert_eq!(policy(&sides), None);
    }

    #[test]
    fn multiple_alternatives_do_not_share_evidence() {
        let pairs = [["код".into(), "кот".into()], ["кот".into(), "рот".into()]];
        let vocab = vocabulary(&pairs);
        let mut counts = HashMap::new();
        for _ in 0..3 {
            slots("закрыл рот рукой", &vocab, |s| {
                train(&mut counts, s)
            });
        }
        let (rows, _) = compact(counts);
        let mut results = Vec::new();
        slots("закрыл кот рукой", &vocab, |s| {
            results.push(prefer(evidence(&rows, s), 1 - s.side))
        });
        assert_eq!(results, [[false, false], [true, true]]);
    }

    #[test]
    fn counterexamples_are_not_pruned_and_boundaries_are_not_context() {
        let pairs = [["кот".into(), "рот".into()]];
        let v = vocabulary(&pairs);
        let mut counts = HashMap::new();
        for _ in 0..3 {
            slots("Открыл рот широко.", &v, |s| {
                train(&mut counts, s)
            });
        }
        let (index, _) = compact(counts.clone());
        let check = |rows: &Index, text: &str| {
            let mut result = Vec::new();
            slots(text, &v, |slot| {
                result.push(prefer(evidence(rows, slot), 1 - slot.side))
            });
            result
        };
        assert_eq!(check(&index, "Он открыл кот широко."), [[true, true]]);
        assert_eq!(check(&index, "Открыл кот вчера."), [[true, false]]);
        assert_eq!(check(&index, "Открыл. кот, широко."), [[false, false]]);
        assert!(check(&index, "Открыл Кот широко. кот-рыболов").is_empty());
        slots("Открыл кот широко.", &v, |s| {
            train(&mut counts, s)
        });
        assert_eq!(
            check(&compact(counts).0, "Открыл кот широко."),
            [[false, false]]
        );
    }
    #[test]
    fn disagreement_or_absent_context_requires_abstention() {
        for counts in [[[0; 2]; 5], [[5, 0], [0, 3], [0, 0], [0, 0], [0, 0]]] {
            for side in 0..2 {
                assert_eq!(prefer(counts, side), [false, false]);
            }
        }
        assert_eq!(sentence_key("a phrase."), sentence_key("a  phrase!"));
    }
}
