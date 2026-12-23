//! Sparse, directed lexical hints. Unlike the offline n-gram experiment,
//! this module never collects statistics from user requests.
mod frames;
mod links;
mod rules;
use crate::{Finding, Language, Speller, Token};
use frames::Frame;
use std::collections::HashSet;

/// Необязательная проверка выбора между двумя словарными словами.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum WordChoice {
    /// Только обычные проверки, включая уже существующие XML-правила.
    #[default]
    Off,
    /// Дополнительные подсказки по узким контекстам. Не автозамена.
    Strict,
}

struct Rule {
    source: &'static str,
    target: &'static str,
    // Alternatives in reading order, separated by '|'. Longer alternatives
    // subsume their prefixes; a single token cannot vote multiple times.
    left: &'static str,
    right: &'static str,
    veto: &'static str,
    threshold: u8,
    require_both: bool,
    frames: &'static [Frame],
    links: &'static [links::Link],
}

impl Rule {
    const fn linked(mut self, links: &'static [links::Link]) -> Self {
        self.links = links;
        self
    }

    const fn with(mut self, frames: &'static [Frame]) -> Self {
        self.frames = frames;
        self
    }
}

fn adjacent(text: &str, a: &Token, b: &Token) -> bool {
    !a.last
        && !b.first
        && a.end < b.start
        && text[a.end..b.start]
            .chars()
            .all(|c| matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}'))
}

fn evidence(text: &str, ts: &[Token], i: usize, patterns: &str, left: bool) -> u8 {
    patterns
        .split('|')
        .filter(|p| !p.is_empty())
        .filter_map(|pattern| {
            let n = pattern.split(' ').count();
            let start = if left { i.checked_sub(n)? } else { i + 1 };
            let group = ts.get(start..start + n)?;
            let window = if left { &ts[start..=i] } else { &ts[i..=i + n] };
            (group
                .iter()
                .map(|t| t.lower.as_str())
                .eq(pattern.split(' '))
                && window.windows(2).all(|w| adjacent(text, &w[0], &w[1])))
            .then_some(n as u8)
        })
        .max()
        .unwrap_or(0)
}

fn blocked(
    ts: &[Token],
    i: usize,
    veto: &str,
    frame: Option<(usize, usize)>,
    governor: Option<usize>,
) -> bool {
    if veto.is_empty() {
        return false;
    }
    // Long frames must not consume the entire exclusion window. Inspect
    // six more neighbours beyond their actual extent, within the sentence.
    let (start, end) = frame.unwrap_or((i, i));
    let mut lo = start;
    let mut hi = end;
    while start - lo < 6 && lo > 0 && !ts[lo].first {
        lo -= 1;
    }
    while hi - end < 6 && hi + 1 < ts.len() && !ts[hi].last {
        hi += 1;
    }
    (lo..=hi).any(|j| {
        // Only contextual tokens count. E.g. «цвет» itself has a second,
        // personal-name reading with lemma «цвета», also a colour veto.
        if j == i || Some(j) == governor {
            return false;
        }
        let t = &ts[j];
        veto.split('|')
            .any(|v| v == t.lower || t.original_readings().iter().any(|r| v == r.lemma))
    })
}

fn choose(
    text: &str,
    ts: &[Token],
    i: usize,
    rules: &[Rule],
    lang: Language,
) -> Option<&'static str> {
    let mut target = None;
    for rule in rules.iter().filter(|r| r.source == ts[i].raw) {
        let left = evidence(text, ts, i, rule.left, true);
        let right = evidence(text, ts, i, rule.right, false);
        // Left evidence alone is unsafe before a nominal head. For example,
        // “turn off the right” may continue with “lamp” or “cooling unit”.
        let nominal = lang == Language::English
            && ts.get(i + 1).is_some_and(|next| {
                adjacent(text, &ts[i], next) && (next.has("NN") || next.has("JJ"))
                    // Words such as "so" can carry a noun reading, but a
                    // subject pronoun starts a separate finite clause. No
                    // evidence beyond the conjunction contributes a vote.
                    && !(matches!(next.lower.as_str(), "so" | "when" | "while" | "although" | "because" | "if")
                        && ts.get(i + 2).is_some_and(|subject| {
                            adjacent(text, next, subject)
                                && matches!(subject.lower.as_str(), "i" | "we" | "you" | "he" | "she" | "it" | "they")
                        }))
            });
        let literal = (!rule.require_both || left > 0 && right > 0)
            && left + right >= rule.threshold
            && (!nominal || right > 0);
        // A frame is a complete alternative, not a way of topping up the
        // score of a partial literal match or supplying its missing side.
        // Exclusions include inflected forms even on the literal route:
        // «на экране» explains «горел яркий цвет» as well as «экран».
        if literal {
            if blocked(ts, i, rule.veto, None, None) {
                continue;
            }
        } else if !rule
            .frames
            .iter()
            .any(|frame| frame.matches(text, ts, i, rule.threshold, nominal, rule.veto))
            && !links::confirmed(text, ts, i, nominal, rule)
        {
            continue;
        }
        if target.is_some_and(|old| old != rule.target) {
            return None;
        }
        target = Some(rule.target);
    }
    target
}

pub(crate) fn suggest(
    text: &str,
    ts: &[Token],
    lang: Language,
    speller: &Speller,
    disabled: &HashSet<&str>,
    personal: &HashSet<String>,
) -> Vec<Finding> {
    let (rules, id, label) = match lang {
        Language::Russian => (rules::RU, "LR_RU_WORD_CHOICE", "Выбор слова"),
        Language::English => (rules::EN, "LR_EN_WORD_CHOICE", "Word choice"),
        Language::Text => return Vec::new(),
    };
    if disabled.contains(id) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, t) in ts.iter().enumerate() {
        if t.ignore_spelling || t.raw != t.lower || personal.contains(t.raw) {
            continue;
        }
        let Some(target) = choose(text, ts, i, rules, lang) else {
            continue;
        };
        if !speller.accepts(t.raw) || !speller.accepts(target) {
            continue;
        }
        let message = match lang {
            Language::Russian => format!("Возможно, вы имели в виду «{target}»?"),
            _ => format!("Did you mean “{target}”?"),
        };
        out.push(Finding::new(
            t.start..t.end,
            id,
            "WORD_CHOICE",
            label,
            &message,
            vec![target.into()],
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_thresholds_are_reachable_with_bounded_context() {
        for rules in [rules::RU, rules::EN] {
            let mut unique = HashSet::new();
            for r in rules {
                assert_ne!(r.source, r.target);
                assert!(unique.insert((r.source, r.target, r.left, r.right, r.threshold)));
                for s in [r.source, r.target] {
                    assert!(s.chars().all(char::is_lowercase) && !s.is_empty(), "{s}");
                }
                let mut max = 0;
                for (s, veto) in [(r.left, false), (r.right, false), (r.veto, true)] {
                    if s.is_empty() {
                        continue;
                    }
                    let n = s
                        .split('|')
                        .map(|p| {
                            assert!(
                                p.split(' ').all(|w| !w.is_empty() && w.to_lowercase() == w),
                                "{p}"
                            );
                            p.split(' ').count() as u8
                        })
                        .max()
                        .unwrap();
                    if veto {
                        assert_eq!(n, 1);
                    } else {
                        assert!(n <= 3);
                        max += n;
                    }
                }
                assert!((1..=max).contains(&r.threshold), "{}", r.source);
                for frame in r.frames {
                    frame.validate(r.threshold);
                }
                for link in r.links {
                    link.validate();
                }
            }
        }
    }

    #[test]
    fn evidence_does_not_stack_cross_boundaries_or_break_ties() {
        let rule = Rule {
            source: "cat",
            target: "hat",
            left: "a|had a",
            right: "on",
            veto: "toy",
            threshold: 3,
            require_both: true,
            frames: &[],
            links: &[],
        };
        let other = Rule {
            target: "bat",
            ..rule
        };
        let check = |s: &str, rules: &[Rule]| {
            let mut cursor = 0;
            let ts: Vec<_> = s
                .split_whitespace()
                .map(|word| {
                    let start = cursor + s[cursor..].find(word).unwrap();
                    cursor = start + word.len();
                    let mut t = Token::capture(word, start, cursor);
                    t.lower = word.into();
                    t.first = start == 0;
                    t.last = word.ends_with('.');
                    t
                })
                .collect();
            choose(
                s,
                &ts,
                ts.iter().position(|t| t.raw == "cat").unwrap(),
                rules,
                Language::English,
            )
        };
        assert_eq!(
            check("had a cat on", std::slice::from_ref(&rule)),
            Some("hat")
        );
        for s in [
            "had a cat",
            "had a\ncat on",
            "had a cat on a toy",
            "toy had a cat on",
        ] {
            assert_eq!(check(s, std::slice::from_ref(&rule)), None);
        }
        let frame = Rule {
            threshold: 2,
            right: "on|on top",
            ..rule
        };
        assert_eq!(check("had a cat", std::slice::from_ref(&frame)), None);
        assert_eq!(check("cat on top", std::slice::from_ref(&frame)), None);
        assert_eq!(check("a cat on", &[frame]), Some("hat"));
        assert_eq!(check("had a cat on", &[rule, other]), None);
    }
}
