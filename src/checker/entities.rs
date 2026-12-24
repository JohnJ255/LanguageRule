//! A bounded, request-local index of likely proper names. It grants spelling
//! exceptions only, never POS readings or immunity to grammar rules.
use super::orthography::{
    acronym, expanded_acronym, name_anchor, name_case, noun_in, place_after, place_before,
    technical, title_before, titled,
};
use crate::{Language, Lexicon, Token};
use std::collections::HashMap;

pub(super) mod english;
mod frames;
mod invariant;
mod parts;
mod personal;

pub(super) use parts::NameParts;

#[derive(Clone, Copy)]
enum Evidence {
    Title,
    Place,
    Label,
    Personal,
    Repeated,
    AccentedRoles,
    Subject,
    Defined,
    Initial,
    LinkedInitial,
    FullName,
    Regnal,
    Qualified,
    Invariant(invariant::Anchor),
    Local(frames::Frame),
}

// The same spelling must occupy a plausible nominal slot in two sentences.
// Sentence-initial capitals alone or two prepositions alone are insufficient.
struct Trace {
    first_sentence: usize,
    repeated: bool,
    interior: bool,
    anchored: bool,
    governed: bool,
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
        let mut accented = Vec::new();
        let mut references = HashMap::new();
        let mut invariant = invariant::Mentions::default();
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
                    if space(i + 4) && predicate(&tokens[i + 4]) {
                        accented.push((i, sentence));
                    }
                }
            }
            // An accented name may be present in the POS lexicon but
            // absent from the US spelling list. Still require a separate
            // syntactic mention; an NNP reading alone is not immunity.
            let accented_name = !ru && !t.raw.is_ascii() && name_anchor(t, false);
            if !t.original_readings().is_empty() && !accented_name {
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
            let evidence = if accented_name {
                None
            } else if native && head.is_some_and(|h| title_before(h, earlier, ru)) {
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
            } else if !ru && native && full_name(text, tokens, i) {
                Some(Evidence::FullName)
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
            // This evidence belongs to this occurrence, not the spelling.
            if !ru && !accented_name && marks[i].is_none() && qualified_name(text, tokens, i) {
                marks[i] = Some(Evidence::Qualified);
            }
            if !ru && marks[i].is_none() && length >= 5 {
                if english::regnal(text, tokens, i) {
                    marks[i] = Some(Evidence::Regnal);
                } else if english::accented_given(text, tokens, i) {
                    marks[i] = Some(Evidence::Initial);
                }
            }
            let indeclinable =
                ru && native && t.lower.ends_with(['и', 'о', 'у', 'е', 'ю', 'э', 'ё']);
            if !native || length < 5 && !indeclinable && (ru || t.raw.is_ascii()) {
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
            let anchor = (indeclinable && !oblique)
                .then(|| invariant::anchor(text, &tokens[i..]))
                .flatten();
            let subject = next.is_some_and(|n| {
                if ru {
                    n.has("VB:Past:") || n.has("VB:Real:") || n.has("VB:Fut:")
                } else {
                    predicate(n)
                }
            }) || anchor.is_some()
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
                                | "join"
                                | "welcome"
                                | "accompany"
                                | "escort"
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
            if indeclinable {
                invariant.observe(text, tokens, i, sentence, anchor, oblique, object);
            } else if !ru && object {
                references.insert(t.raw, (sentence, i));
            }
            // In questions the auxiliary precedes the subject, but in
            // the answer the finite verb follows it. Require a separate
            // sentence as with longer names; a single accent is not enough.
            let short_accent = !ru && length == 4 && !t.raw.is_ascii();
            let inverted = short_accent
                && prev.is_some_and(|v| matches!(v.lower.as_str(), "does" | "did"))
                && next.is_some_and(|v| v.has("VB"));
            if (length >= 5 || short_accent)
                && (evidence.is_some() || subject || oblique || object || inverted)
            {
                let trace = traces.entry(t.raw).or_insert(Trace {
                    first_sentence: sentence,
                    repeated: false,
                    interior: false,
                    anchored: false,
                    governed: false,
                });
                trace.repeated |= trace.first_sentence != sentence;
                trace.interior |= !t.first;
                trace.anchored |= subject || evidence.is_some();
                trace.governed |= object || oblique;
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
                marks[i] = Some(if !ru && !tokens[i].raw.is_ascii() && trace.governed {
                    Evidence::AccentedRoles
                } else {
                    Evidence::Repeated
                });
            }
        }
        for i in positions {
            if subjects[tokens[i].raw].confirmed
                && matches!(marks[i], None | Some(Evidence::Repeated))
            {
                marks[i] = Some(Evidence::Subject);
            }
        }
        invariant.confirm(&mut marks);
        // A second, governed mention can corroborate just one component
        // of an accented full name. Do not propagate the exception to
        // arbitrary tokens with that spelling (or across requests).
        for (i, first) in accented {
            for j in [i, i + 3] {
                if let Some(&(other, k)) = references.get(tokens[j].raw) {
                    if other != first {
                        for index in [i, i + 3, k] {
                            marks[index] = Some(Evidence::LinkedInitial);
                        }
                    }
                }
            }
        }
        // These frames license a particular position, not a new entry in
        // the request's introduction or repetition maps.
        frames::mark(text, tokens, ru, &mut marks);
        Self(marks)
    }

    pub(super) fn protects(&self, i: usize, t: &Token, lex: &Lexicon, choices: &[String]) -> bool {
        let Some(evidence) = self.0[i] else {
            return false;
        };
        if let Evidence::Local(frame) = evidence {
            return frame.permits(lex, t, choices);
        }
        if choices.is_empty() || matches!(evidence, Evidence::Defined) {
            return true;
        }
        if let Evidence::Invariant(anchor) = evidence {
            return anchor.permits(lex, t, choices);
        }
        if matches!(evidence, Evidence::FullName) {
            return weak_corrections(lex, t, choices);
        }
        if matches!(evidence, Evidence::Qualified) {
            return distant(t.raw, choices);
        }
        if matches!(evidence, Evidence::Regnal) {
            let lower: Vec<_> = t.lower.chars().collect();
            return choices
                .iter()
                .all(|s| !near(&lower, s) || english::split(t.raw, s));
        }
        let repeated_accent = lex.lang == Language::English
            && matches!(evidence, Evidence::Repeated | Evidence::AccentedRoles)
            && !t.raw.is_ascii();
        let titled_accent = lex.lang == Language::English
            && matches!(evidence, Evidence::Title)
            && !t.raw.is_ascii()
            && choices.iter().any(|s| {
                s.is_ascii()
                    && s.len() == t.raw.chars().count()
                    && lex.analyze(s).iter().any(|r| r.pos == "NNP")
            });
        if matches!(evidence, Evidence::Initial | Evidence::LinkedInitial)
            || repeated_accent
            || titled_accent
        {
            // A known name may be stored without its accent. Retain alerts
            // for transpositions, deleted/doubled letters and other close
            // candidates that would also change an ASCII letter.
            let lower: Vec<_> = t.lower.chars().collect();
            return !choices.iter().any(|s| {
                // A POS dictionary can lack the spelling in the text.
                // An alternative name differing by one letter is weak
                // evidence when both a governed and a subject position
                // support the same accent. Keep omissions and transpositions.
                if repeated_accent
                    && (name_anchor(t, false)
                        || matches!(evidence, Evidence::AccentedRoles)
                            && s.chars().any(|c| !c.is_ascii() && t.raw.contains(c)))
                    && s.chars().count() == lower.len()
                    && lower
                        .iter()
                        .copied()
                        .zip(s.chars().flat_map(char::to_lowercase))
                        .filter(|(a, b)| a != b)
                        .count()
                        == 1
                    && lex.analyze(s).iter().any(|r| r.pos == "NNP")
                {
                    return false;
                }
                if matches!(evidence, Evidence::LinkedInitial)
                    && lower.len() >= 5
                    && !t.lower.ends_with('s')
                    && s.strip_suffix('s') == Some(t.raw)
                    && lex.analyze(s).iter().any(|r| r.pos == "NNP")
                {
                    return false;
                }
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

fn predicate(t: &Token) -> bool {
    t.has("VBD") || t.has("VBZ") || t.has("MD")
}

fn locative(t: &Token) -> bool {
    (t.has("IN") || t.has("TO"))
        && matches!(
            t.lower.as_str(),
            "in" | "at" | "from" | "to" | "near" | "around" | "through" | "outside"
        )
}

// An ordinary lower-case noun like "town" does not confer name status by
// itself. Require a locative preposition on the other side, or a possessive
// determiner and a relationship noun introducing a subject with a predicate.
fn qualified_name(text: &str, ts: &[Token], i: usize) -> bool {
    let (Some(prev), Some(next)) = (i.checked_sub(1), ts.get(i + 1)) else {
        return false;
    };
    if !spaced(text, &ts[prev..=i + 1]) {
        return false;
    }
    let role = &ts[prev];
    if locative(role)
        && next.raw == next.lower
        && !next.has("NNS")
        && noun_in(
            next,
            &[
                "village", "town", "city", "township", "district", "province",
            ],
        )
    {
        return true;
    }
    prev > 0
        && predicate(next)
        && ts[prev - 1].has("PRP$")
        && spaced(text, &ts[prev - 1..=prev])
        && role.raw == role.lower
        && !role.has("NNS")
        && noun_in(
            role,
            &[
                "partner",
                "friend",
                "colleague",
                "husband",
                "wife",
                "brother",
                "sister",
                "daughter",
                "son",
                "cousin",
                "uncle",
                "aunt",
            ],
        )
}

// A business or landmark can be introduced by a possessive, without a
// title or another person. Never generalize this to any capitalized owner:
// a venue noun and a local anchor are both required.
pub(super) fn proprietor<'a>(text: &str, ts: &[Token<'a>], i: usize) -> Option<&'a str> {
    if let Some(stem) = i.checked_sub(1).and_then(|j| frames::owner(text, ts, j)) {
        return Some(stem);
    }
    let t = &ts[i];
    let stem = t
        .raw
        .strip_suffix("'s")
        .or_else(|| t.raw.strip_suffix("’s"))?;
    let left = i.checked_sub(1)?;
    let next = ts.get(i + 1)?;
    if !t.original_readings().is_empty()
        || !(5..=40).contains(&stem.chars().count())
        || !name_case(stem, false)
        || !spaced(text, &ts[left..=i + 1])
    {
        return None;
    }
    let venue = |n: &Token| {
        n.raw == n.lower
            && !n.has("NNS")
            && noun_in(
                n,
                &[
                    "restaurant",
                    "hotel",
                    "cafe",
                    "café",
                    "bar",
                    "bakery",
                    "store",
                    "shop",
                    "pub",
                    "inn",
                    "theater",
                    "theatre",
                    "gallery",
                    "hall",
                    "museum",
                    "stadium",
                ],
            )
    };
    let place = locative(&ts[left]);
    if place && venue(next) {
        return Some(stem);
    }
    let head = ts.get(i + 2)?;
    ((place || ts[left].lower == "the")
        && next.raw == next.lower
        && (next.has("JJ") || next.has("NN"))
        && spaced(text, &ts[i + 1..=i + 2])
        && venue(head))
    .then_some(stem)
}

pub(super) fn distant(word: &str, choices: &[String]) -> bool {
    let lower: Vec<_> = word.chars().flat_map(char::to_lowercase).collect();
    !choices.iter().any(|s| near(&lower, s))
}

// Require a complete title-cased span with either a dictionary name or
// two unknown components in an independently licensed nominal position.
fn full_name(text: &str, ts: &[Token], i: usize) -> bool {
    let component = |n: &Token| {
        name_anchor(n, false)
            || (n.original_readings().is_empty()
                && (4..=40).contains(&n.raw.chars().count())
                && name_case(n.raw, false))
    };
    let mut start = i;
    let mut end = i;
    while start > 0
        && i - start < 3
        && spaced(text, &ts[start - 1..=start])
        && component(&ts[start - 1])
    {
        start -= 1;
    }
    while end + 1 < ts.len()
        && end - start < 3
        && spaced(text, &ts[end..=end + 1])
        && component(&ts[end + 1])
    {
        end += 1;
    }
    if !(1..=2).contains(&(end - start)) {
        return false;
    }
    let head = start
        .checked_sub(1)
        .map(|j| &ts[j])
        .filter(|_| spaced(text, &ts[start - 1..=start]));
    let tail = ts.get(end + 1).filter(|_| spaced(text, &ts[end..=end + 1]));
    ts[start..=end].iter().any(|n| name_anchor(n, false))
        || tail.is_some_and(predicate)
        || head.is_some_and(|h| h.has("IN") || h.has("TO") || h.has("VB"))
}

fn weak_corrections(lex: &Lexicon, t: &Token, choices: &[String]) -> bool {
    let lower: Vec<_> = t.lower.chars().collect();
    // Competing boundaries inside a surname do not confirm a missing
    // space. A single split or an actual letter edit is still actionable.
    let ambiguous_split =
        lower.len() >= 6 && choices.iter().filter(|s| english::split(t.raw, s)).count() >= 2;
    choices.iter().all(|s| {
        if !near(&lower, s) || ambiguous_split && english::split(t.raw, s) {
            return true;
        }
        // Preserve insertions, omissions, swaps and plausible alternatives
        // from the name lexicon. A common verb is poor contrary evidence.
        s.chars().count() == lower.len()
            && lower.len() >= 5
            && lower
                .iter()
                .copied()
                .zip(s.chars().flat_map(char::to_lowercase))
                .filter(|(a, b)| a != b)
                .count()
                == 1
            && lex.analyze(s).iter().all(|r| r.pos != "NNP")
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
