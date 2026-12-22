//! A bounded, request-local index of likely proper names. It grants spelling
//! exceptions only, never POS readings or immunity to grammar rules.
use super::orthography::{
    name_anchor, noun_in, place_after, place_before, technical, title_before, titled,
};
use crate::{Language, Lexicon, Token};
use std::collections::HashMap;

#[derive(Clone, Copy)]
enum Evidence {
    Title,
    Place,
    Label,
    Personal,
    Repeated,
}

// The same spelling must occupy a plausible nominal slot in two sentences.
// Sentence-initial capitals alone or two prepositions alone are insufficient.
struct Trace {
    first_sentence: usize,
    repeated: bool,
    interior: bool,
    anchored: bool,
}

pub(super) struct Mentions(Vec<Option<Evidence>>);

impl Mentions {
    pub(super) fn recognize(text: &str, tokens: &[Token], ru: bool) -> Self {
        let mut marks = vec![None; tokens.len()];
        let mut introduced = HashMap::new();
        let mut traces = HashMap::new();
        let mut pending = Vec::new();
        let mut sentence = 0;
        let space = |i: usize| {
            i > 0
                && i < tokens.len()
                && !tokens[i].first
                && &text[tokens[i - 1].end..tokens[i].start] == " "
        };
        for (i, t) in tokens.iter().enumerate() {
            sentence += usize::from(t.first);
            if !t.original_readings().is_empty()
                || !t.raw.starts_with(char::is_uppercase)
                || !(4..=40).contains(&t.raw.chars().count())
            {
                continue;
            }
            let native = titled(t.raw, ru);
            if !(native || ru && titled(t.raw, false)) {
                continue;
            }

            // Follow at most two intermediate components of the same script.
            // Punctuation, line breaks and ordinary capitalized words end a span.
            let mut start = i;
            if native {
                while i - start < 2 && space(start) {
                    let prev = &tokens[start - 1];
                    if title_before(prev, None, ru)
                        || place_before(prev, None, ru)
                        || !(titled(prev.raw, ru)
                            && (name_anchor(prev, ru)
                                || (prev.original_readings().is_empty()
                                    && prev.raw.chars().count() >= 4)))
                    {
                        break;
                    }
                    start -= 1;
                }
            }
            let prev = space(i).then(|| &tokens[i - 1]);
            let next = space(i + 1).then(|| &tokens[i + 1]);
            let head = space(start).then(|| &tokens[start - 1]);
            let earlier = head.and_then(|p| {
                let q = tokens.get(start.checked_sub(2)?)?;
                (!p.first && &text[q.end..p.start] == if p.raw == "." { "" } else { " " })
                    .then_some(q)
            });
            let evidence = if native && head.is_some_and(|h| title_before(h, earlier, ru)) {
                Some(Evidence::Title)
            } else if native
                && (head.is_some_and(|h| place_before(h, earlier, ru))
                    || !ru && next.is_some_and(place_after))
            {
                Some(Evidence::Place)
            } else if prev.into_iter().chain(next).any(|p| technical(p, ru))
                || organization(text, tokens, i, ru)
                || ru
                    && !native
                    && prev.is_some_and(|p| matches!(p.lower.as_str(), "в" | "из" | "через"))
                    && space(i - 1)
                    && noun_in(
                        &tokens[i - 2],
                        &[
                            "документ",
                            "файл",
                            "изображение",
                            "рисунок",
                            "снимок",
                            "фотография",
                            "чертёж",
                            "проект",
                            "таблица",
                        ],
                    )
            {
                Some(Evidence::Label)
            } else if native && prev.into_iter().chain(next).any(|n| name_anchor(n, ru)) {
                Some(Evidence::Personal)
            } else {
                None
            };
            let oblique = prev.is_some_and(|p| {
                if ru {
                    p.has("PREP")
                } else {
                    p.has("IN") || p.has("TO")
                }
            });
            if let Some(source) = evidence {
                // Remember the first introduction, never the verdict. The
                // same suggestion guard also applies to later occurrences.
                introduced.entry(t.raw).or_insert((sentence, source));
                marks[i] = evidence;
            } else if let Some((earlier, source)) = introduced.get(t.raw) {
                if *earlier < sentence && (next.is_some_and(|n| n.has("VB")) || oblique) {
                    marks[i] = Some(*source);
                }
            }
            if !native || t.raw.chars().count() < 5 {
                continue;
            }
            let subject = next.is_some_and(|n| {
                if ru {
                    n.has("VB:Past:") || n.has("VB:Real:") || n.has("VB:Fut:")
                } else {
                    n.has("VBD") || n.has("VBZ") || n.has("MD")
                }
            });
            let object = prev.is_some_and(|p| {
                p.readings.iter().any(|r| {
                    r.pos.starts_with("VB")
                        && matches!(
                            r.lemma.as_str(),
                            "meet"
                                | "see"
                                | "call"
                                | "ask"
                                | "visit"
                                | "greet"
                                | "встретить"
                                | "видеть"
                                | "увидеть"
                                | "позвать"
                                | "спросить"
                                | "посетить"
                                | "приветствовать"
                        )
                })
            });
            if evidence.is_some() || subject || oblique || object {
                let trace = traces.entry(t.raw).or_insert(Trace {
                    first_sentence: sentence,
                    repeated: false,
                    interior: false,
                    anchored: false,
                });
                trace.repeated |= trace.first_sentence != sentence;
                trace.interior |= !t.first;
                trace.anchored |= subject || evidence.is_some();
                if marks[i].is_none() {
                    pending.push(i);
                }
            }
        }
        // Only revisit eligible positions, not every occurrence of the word.
        // In particular a later title can corroborate an earlier subject.
        for i in pending {
            let trace = &traces[tokens[i].raw];
            if trace.repeated && trace.interior && trace.anchored {
                marks[i] = Some(Evidence::Repeated);
            }
        }
        Self(marks)
    }

    pub(super) fn protects(&self, i: usize, t: &Token, lex: &Lexicon, choices: &[String]) -> bool {
        let Some(evidence) = self.0[i] else {
            return false;
        };
        if choices.is_empty() {
            return true;
        }
        if matches!(evidence, Evidence::Repeated) {
            let lower: Vec<_> = t.lower.chars().collect();
            return !choices.iter().any(|s| near(&lower, s));
        }
        // Bare adjacency and a commercial label cannot overrule corrections.
        // A title or geographical head is stronger evidence, but never hide
        // a single nearby alternative or an obvious transposition.
        if !matches!(evidence, Evidence::Title | Evidence::Place) {
            return false;
        }
        let mut words = choices.iter().filter(|s| !s.contains(' '));
        let count = words.clone().count();
        if count == 0 {
            return t.raw.chars().count() >= 7;
        }
        if count < 2 || t.raw.chars().count() < 5 {
            return false;
        }
        let lower: Vec<_> = t.lower.chars().collect();
        if !words.clone().any(|s| near(&lower, s)) {
            return true;
        }
        // Several competing given names with different initials are weak
        // evidence against a fictional first name following a formal title.
        matches!(evidence, Evidence::Title)
            && lex.lang == Language::Russian
            && lower.len() >= 7
            && (3..=4).contains(&count)
            && words
                .clone()
                .filter(|s| s.chars().next() != t.raw.chars().next())
                .count()
                >= 2
            && words.all(|s| {
                let rs = lex.analyze(s);
                (s.chars().count() == lower.len() || t.raw.ends_with(s.to_lowercase().as_str()))
                    && !rs.is_empty()
                    && rs.iter().all(|r| r.pos.starts_with("NN:Name:"))
            })
    }
}

// Legal suffixes and delimited company names require exact typography;
// quotation marks on their own are not an entity marker.
fn organization(text: &str, tokens: &[Token], i: usize, ru: bool) -> bool {
    let t = &tokens[i];
    let Some(next) = tokens.get(i + 1).filter(|n| !n.first) else {
        return false;
    };
    if !ru {
        return &text[t.end..next.start] == " "
            && matches!(
                next.raw,
                "LLC"
                    | "Ltd"
                    | "Inc"
                    | "Corp"
                    | "Corporation"
                    | "Holdings"
                    | "Studios"
                    | "Systems"
                    | "Press"
            );
    }
    i >= 2
        && !tokens[i - 1].first
        && &text[tokens[i - 2].end..t.start] == " «"
        && next.raw == "»"
        && next.start == t.end
        && (matches!(tokens[i - 2].raw, "ООО" | "АО" | "ПАО" | "ЗАО")
            || noun_in(
                &tokens[i - 2],
                &["организация", "компания", "фирма", "издательство", "студия"],
            )
            || technical(&tokens[i - 2], true))
}

// Same one-edit neighborhood as the speller, evaluated only on suggestions
// already in hand. Unicode scalar comparison, including adjacent swaps.
fn near(a: &[char], candidate: &str) -> bool {
    let b: Vec<_> = candidate.chars().flat_map(char::to_lowercase).collect();
    let prefix = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[prefix..], &b[prefix..]);
    match x.len().cmp(&y.len()) {
        std::cmp::Ordering::Less => x == &y[1..],
        std::cmp::Ordering::Greater => &x[1..] == y,
        std::cmp::Ordering::Equal => {
            x.is_empty()
                || x[1..] == y[1..]
                || x.len() >= 2 && x[0] == y[1] && x[1] == y[0] && x[2..] == y[2..]
        }
    }
}
