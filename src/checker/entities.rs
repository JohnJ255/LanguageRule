//! A bounded, request-local index of likely proper names. It grants spelling
//! exceptions only, never POS readings or immunity to grammar rules.
use super::orthography::{
    acronym, expanded_acronym, name_anchor, name_case, noun_in, place_after, place_before,
    technical, title_before, titled,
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
    Subject,
    Defined,
    Initial,
}

// The same spelling must occupy a plausible nominal slot in two sentences.
// Sentence-initial capitals alone or two prepositions alone are insufficient.
struct Trace {
    first_sentence: usize,
    repeated: bool,
    interior: bool,
    anchored: bool,
}

// Two independent clauses can corroborate a name even if the dictionary
// supplies several competing personal names. Don't borrow the interior
// occurrence from a prepositional phrase or a title elsewhere.
struct Subject<'a> {
    sentence: usize,
    lemma: &'a str,
    initial: bool,
    confirmed: bool,
}

pub(super) struct Mentions(Vec<Option<Evidence>>);

impl Mentions {
    pub(super) fn recognize(text: &str, tokens: &[Token], ru: bool) -> Self {
        let mut marks = vec![None; tokens.len()];
        let mut introduced = HashMap::new();
        let mut traces = HashMap::new();
        let mut pending = Vec::new();
        let mut subjects = HashMap::new();
        let mut positions = Vec::new();
        let mut definitions = HashMap::new();
        let mut initials = HashMap::new();
        let mut sentence = 0;
        let space = |i: usize| {
            i > 0
                && i < tokens.len()
                && !tokens[i].first
                && &text[tokens[i - 1].end..tokens[i].start] == " "
        };
        for (i, t) in tokens.iter().enumerate() {
            sentence += usize::from(t.first);
            if !t.raw.starts_with(char::is_uppercase) {
                continue;
            }
            // Link a full "First M. Last" only with a dictionary anchor.
            // For two unknown names require the entire accented group to
            // recur in a separate sentence, not just a repeated surname.
            if !ru && initial_group(text, &tokens[i..]) {
                let last = &tokens[i + 3];
                if name_anchor(t, false) && last.original_readings().is_empty() {
                    marks[i + 3] = Some(Evidence::Initial);
                } else if name_anchor(last, false) && t.original_readings().is_empty() {
                    marks[i] = Some(Evidence::Initial);
                } else if t.original_readings().is_empty()
                    && last.original_readings().is_empty()
                    && !(t.raw.is_ascii() && last.raw.is_ascii())
                    && t.raw.chars().count() >= 4
                    && last.raw.chars().count() >= 4
                {
                    let (first, prior) = *initials
                        .entry(&text[t.start..last.end])
                        .or_insert((i, sentence));
                    if prior < sentence {
                        for j in [first, first + 3, i, i + 3] {
                            marks[j] = Some(Evidence::Initial);
                        }
                    }
                }
            }
            if !t.original_readings().is_empty() {
                continue;
            }
            if !ru && t.raw.len() >= 3 && acronym(t.raw) {
                // A verified expansion is stronger than a spelling neighbour.
                // Later mentions need an exact case-sensitive match and a
                // determiner, preposition, or predicate in the same sentence.
                if expanded_acronym(text, tokens, i) {
                    definitions.entry(t.raw).or_insert(sentence);
                    marks[i] = Some(Evidence::Defined);
                } else if definitions
                    .get(t.raw)
                    .is_some_and(|&start| start < sentence)
                    && ((space(i)
                        && matches!(
                            tokens[i - 1].lower.as_str(),
                            "the" | "of" | "for" | "at" | "by" | "in" | "from" | "to" | "with"
                        ))
                        || (space(i + 1) && (tokens[i + 1].has("VB") || tokens[i + 1].has("MD"))))
                {
                    marks[i] = Some(Evidence::Defined);
                }
                continue;
            }
            let length = t.raw.chars().count();
            if !(4..=40).contains(&length) {
                continue;
            }
            let native = name_case(t.raw, ru);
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
            if !native || length < 5 {
                continue;
            }
            if ru && !oblique && length >= 6 {
                let after = space(i + 2).then(|| &tokens[i + 2]);
                if let Some(lemma) = past_predicate(t, next, after) {
                    let prior = subjects.entry(t.raw).or_insert(Subject {
                        sentence,
                        lemma,
                        initial: t.first,
                        confirmed: false,
                    });
                    prior.confirmed |= prior.sentence != sentence
                        && prior.lemma != lemma
                        && !(prior.initial && t.first);
                    positions.push(i);
                }
            }
            let indeclinable = ru && t.lower.ends_with(['и', 'о', 'у', 'е', 'ю', 'э', 'ё']);
            let subject = next.is_some_and(|n| {
                if ru {
                    n.has("VB:Past:") || n.has("VB:Real:") || n.has("VB:Fut:")
                } else {
                    n.has("VBD") || n.has("VBZ") || n.has("MD")
                }
            }) || (indeclinable && !oblique && spaced_predicate(text, &tokens[i..]))
                || (!ru && !t.raw.is_ascii() && coordinated_subject(text, &tokens[i..]));
            let object = prev.is_some_and(|p| {
                if indeclinable
                    && (p.lower == "навстречу"
                        || p.has("VB:Past:TRANS:")
                            && space(i - 1)
                            && tokens[i - 2]
                                .readings
                                .iter()
                                .any(|r| r.pos.starts_with("NN:Anim:") && r.pos.ends_with(":Nom")))
                {
                    return true;
                }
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
                                | "entrust"
                                | "invite"
                                | "appoint"
                                | "thank"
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
        for i in positions {
            if subjects[tokens[i].raw].confirmed
                && matches!(marks[i], None | Some(Evidence::Repeated))
            {
                marks[i] = Some(Evidence::Subject);
            }
        }
        Self(marks)
    }

    pub(super) fn protects(&self, i: usize, t: &Token, lex: &Lexicon, choices: &[String]) -> bool {
        let Some(evidence) = self.0[i] else {
            return false;
        };
        if choices.is_empty() || matches!(evidence, Evidence::Defined) {
            return true;
        }
        if matches!(evidence, Evidence::Initial) {
            // A known name may be stored without its accent. Retain alerts
            // for transpositions, deleted/doubled letters and other close
            // candidates that would also change an ASCII letter.
            let lower: Vec<_> = t.lower.chars().collect();
            return !choices.iter().any(|s| {
                near(&lower, s)
                    && (s.chars().count() != lower.len()
                        || lower
                            .iter()
                            .copied()
                            .zip(s.chars().flat_map(char::to_lowercase))
                            .any(|(a, b)| a != b && a.is_ascii()))
            });
        }
        if matches!(evidence, Evidence::Repeated | Evidence::Subject) {
            let lower: Vec<_> = t.lower.chars().collect();
            // A space inserted between two dictionary fragments is not a
            // close name. Keep single-token neighbours and short splits
            // actionable even for a repeated, apparently indeclinable name.
            let long_invariant = lex.lang == Language::Russian
                && lower.len() >= 7
                && t.lower.ends_with(['и', 'о', 'у', 'е', 'ю', 'э', 'ё']);
            return !choices.iter().any(|s| {
                let split = long_invariant
                    && s.split_once(' ').is_some_and(|(a, b)| {
                        a.chars().count() >= 3 && b.chars().count() >= 3 && !b.contains(' ')
                    });
                !split && near(&lower, s)
            }) || matches!(evidence, Evidence::Subject)
                && competing_names(lex, &lower, choices);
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

fn initial_group(text: &str, ts: &[Token]) -> bool {
    let [first, letter, dot, last, ..] = ts else {
        return false;
    };
    letter.raw.len() == 1
        && letter.raw.as_bytes()[0].is_ascii_uppercase()
        && dot.raw == "."
        && !letter.first
        && !last.first
        && &text[first.end..letter.start] == " "
        && letter.end == dot.start
        && &text[dot.end..last.start] == " "
        && [first, last]
            .iter()
            .all(|t| (3..=40).contains(&t.raw.chars().count()) && name_case(t.raw, false))
}

fn spaced(text: &str, ts: &[Token]) -> bool {
    ts.windows(2)
        .all(|w| !w[1].first && &text[w[0].end..w[1].start] == " ")
}

// A probable indeclinable subject can be separated from its verb by a
// single adjunct. Keep this bounded and forbid crossing another subject.
fn spaced_predicate(text: &str, ts: &[Token]) -> bool {
    let [_, modifier, next, ..] = ts else {
        return false;
    };
    let index = if modifier.has("ADV")
        || modifier.raw == "не"
        || modifier.has("Ord:Masc:T")
        || modifier.has("Ord:Fem:T")
    {
        2
    } else if ts.len() >= 4
        && matches!(modifier.lower.as_str(), "весь" | "всю" | "всё" | "все")
        && noun_in(next, &["день", "вечер", "ночь", "утро", "неделя", "время"])
    {
        3
    } else {
        return false;
    };
    spaced(text, &ts[..=index])
        && ts[index].readings.iter().any(|r| {
            r.pos.starts_with("VB:Past:") && (r.pos.ends_with(":Masc") || r.pos.ends_with(":Fem"))
        })
}

fn coordinated_subject(text: &str, ts: &[Token]) -> bool {
    let [_, conjunction, owner, group, verb, ..] = ts else {
        return false;
    };
    conjunction.raw == "and"
        && matches!(owner.raw, "his" | "her" | "their")
        && group.has("NNS")
        && (verb.has("VBD") || verb.has("VBP") || verb.has("MD"))
        && spaced(text, &ts[..5])
}

// Restrict the stronger Russian signal to unambiguous singular past verbs
// agreeing with the likely nominative ending. Bridge one adverb, negation
// or agreeing instrumental ordinal, never punctuation or a sentence break.
fn past_predicate<'a>(
    name: &Token,
    next: Option<&'a Token>,
    after: Option<&'a Token>,
) -> Option<&'a str> {
    let (gender, ordinal) = match name.lower.chars().next_back()? {
        'а' | 'я' => (":Fem", "Ord:Fem:T"),
        'е' | 'ё' | 'и' | 'о' | 'у' | 'ы' | 'э' | 'ю' | 'ъ' => return None,
        _ => (":Masc", "Ord:Masc:T"),
    };
    let next = next?;
    let verb = if next.has("ADV") || next.raw == "не" || next.has(ordinal) {
        after?
    } else {
        next
    };
    let lemma = &verb.readings.first()?.lemma;
    verb.readings
        .iter()
        .all(|r| r.pos.starts_with("VB:Past:") && r.pos.ends_with(gender) && &r.lemma == lemma)
        .then_some(lemma)
}

// Several cases of one name do not constitute independent alternatives.
// Require personal names with different initials, and only nominal readings
// throughout. A dropped letter, doubled letter or swap remains actionable.
fn competing_names(lex: &Lexicon, lower: &[char], choices: &[String]) -> bool {
    let words = choices.iter().filter(|s| !s.contains(' '));
    if !(2..=8).contains(&words.clone().count()) {
        return false;
    }
    let mut initial = None;
    let mut distinct = false;
    for word in words {
        let other: Vec<_> = word.chars().flat_map(char::to_lowercase).collect();
        // Allow one substitution or a shorter name sharing an entire edge.
        // Never explain an internal insertion as a different name.
        if other.len() == lower.len() {
            if lower.iter().zip(&other).filter(|(a, b)| a != b).count() != 1 {
                return false;
            }
        } else if other.len() + 1 != lower.len()
            || !(other == lower[1..] && lower[0] != lower[1]
                || other == lower[..other.len()] && lower.last() != other.last())
        {
            return false;
        }
        let readings = lex.analyze(word);
        if readings.is_empty() || readings.iter().any(|r| !r.pos.starts_with("NN:")) {
            return false;
        }
        if readings
            .iter()
            .any(|r| r.pos.starts_with("NN:Name:") || r.pos.starts_with("NN:Fam:"))
        {
            distinct |= *initial.get_or_insert(other[0]) != other[0];
        }
    }
    distinct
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
pub(super) fn near(a: &[char], candidate: &str) -> bool {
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
