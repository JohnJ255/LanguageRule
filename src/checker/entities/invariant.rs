//! Cross-role evidence for Russian names that do not change case.
use super::{near, noun_in, spaced, Evidence, Lexicon, Token};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Anchor {
    Masc,
    Fem,
    Present,
    Recipient,
}

// Allow one short adjunct, not an arbitrary gap or a second subject.
pub(super) fn anchor(text: &str, ts: &[Token]) -> Option<Anchor> {
    let first = ts.get(1)?;
    let second = ts.get(2);
    let index = if first.raw == "ни" && second?.raw == "разу" && ts.get(3)?.raw == "не" {
        4
    } else if matches!(first.raw, "весь" | "всю" | "всё" | "все")
        && noun_in(
            second?,
            &["день", "вечер", "ночь", "утро", "неделя", "время"],
        )
    {
        3
    } else if first.has("ADV") && matches!(second?.raw, "же" | "не") {
        3
    } else if first.has("ADV")
        || first.raw == "не"
        || first.has("Ord:Masc:T")
        || first.has("Ord:Fem:T")
    {
        2
    } else {
        1
    };
    let verb = ts.get(index)?;
    if !spaced(text, &ts[..=index]) {
        return None;
    }
    let r = verb.readings.iter().find(|r| r.pos.starts_with("VB:"))?;
    if r.pos.starts_with("VB:Past:") {
        if r.pos.ends_with(":Masc") && !first.has("Ord:Fem:T") {
            return Some(Anchor::Masc);
        }
        if r.pos.ends_with(":Fem") && !first.has("Ord:Masc:T") {
            return Some(Anchor::Fem);
        }
        // An implicit plural agent assigning a task to an initial dative.
        if index == 1
            && ts[0].first
            && r.pos.ends_with(":PL")
            && matches!(
                r.lemma.as_str(),
                "поручить"
                    | "доверить"
                    | "разрешить"
                    | "запретить"
                    | "приказать"
                    | "предложить"
                    | "велеть"
                    | "позволить"
            )
            && second?.has("VB:INF:")
            && spaced(text, &ts[..3])
        {
            return Some(Anchor::Recipient);
        }
    } else if r.pos.ends_with(":Sin:P3") {
        return Some(Anchor::Present);
    }
    None
}

#[derive(Default)]
pub(super) struct Mentions<'a>(HashMap<&'a str, Vec<Mention>>);

struct Mention {
    index: usize,
    sentence: usize,
    anchor: Option<Anchor>,
}

impl<'a> Mentions<'a> {
    pub(super) fn observe(
        &mut self,
        text: &str,
        ts: &[Token<'a>],
        i: usize,
        sentence: usize,
        anchor: Option<Anchor>,
        oblique: bool,
        object: bool,
    ) {
        let name = ts[i].raw;
        // In a personal clause a dative can be attached to an
        // intransitive verb, or precede its separate direct object.
        // A pronoun alone cannot license every following verb.
        let personal = i >= 2
            && spaced(text, &ts[i - 2..=i])
            && (ts[i - 2].has("PNN:Sin:Nom") || ts[i - 2].has("PNN:PL:Nom"))
            && ts[i - 1].readings.iter().any(|r| {
                r.pos.starts_with("VB:Past:")
                    && matches!(
                        r.lemma.as_str(),
                        "верить"
                            | "поверить"
                            | "доверять"
                            | "доверить"
                            | "помочь"
                            | "помогать"
                            | "поручить"
                            | "вручить"
                            | "дать"
                            | "отдать"
                            | "подарить"
                            | "передать"
                            | "вернуть"
                            | "показать"
                            | "посоветовать"
                    )
            });
        // A nominal dependency may itself introduce a genitive complement.
        let governed = oblique
            || i >= 2
                && spaced(text, &ts[i - 2..=i])
                && ts[i - 2].has("PREP")
                && noun_in(
                    &ts[i - 1],
                    &[
                        "просьба",
                        "совет",
                        "приказ",
                        "предложение",
                        "помощь",
                        "разрешение",
                        "голос",
                        "шаг",
                        "ответ",
                        "слово",
                        "письмо",
                        "имя",
                        "взгляд",
                        "рука",
                        "плечо",
                    ],
                );
        // A call can put the person after the destination ("позвали
        // к телефону ..."). The prepositional phrase alone is not enough.
        let summoned = i >= 3
            && ts[i - 2].lower == "к"
            && matches!(
                ts[i - 1].raw,
                "телефону" | "микрофону" | "доске" | "трибуне"
            )
            && spaced(text, &ts[i - 3..=i])
            && ts[i - 3].readings.iter().any(|r| {
                r.pos.starts_with("VB:Past:")
                    && matches!(
                        r.lemma.as_str(),
                        "позвать" | "вызвать" | "попросить" | "пригласить"
                    )
            });
        let object = object || personal || summoned;
        if !governed && !object && anchor.is_none() {
            return;
        }
        // A near match on a long word is more informative. For these
        // require overt case government instead of a possible verb object.
        if !governed && object && name.chars().count() > 6 {
            return;
        }
        self.0.entry(name).or_default().push(Mention {
            index: i,
            sentence,
            anchor: if governed || object { None } else { anchor },
        });
    }

    pub(super) fn confirm(self, marks: &mut [Option<Evidence>]) {
        for slots in self.0.values() {
            // A present-tense subject is compatible with either gender.
            // Choosing the first observation made recognition depend on
            // sentence order. Reject conflicting evidence instead.
            let has = |kind| slots.iter().any(|s| s.anchor == Some(kind));
            let agreement = match (has(Anchor::Masc), has(Anchor::Fem)) {
                (true, true) => continue,
                (true, false) => Anchor::Masc,
                (false, true) => Anchor::Fem,
                _ if has(Anchor::Present) => Anchor::Present,
                _ if has(Anchor::Recipient) => Anchor::Recipient,
                _ => continue,
            };
            let compatible =
                |s: &Mention| s.anchor == Some(agreement) || s.anchor == Some(Anchor::Present);
            // The earliest and latest sentences suffice to tell whether
            // there is evidence in a different sentence, even for a name
            // repeated thousands of times.
            let extent = |subject: bool| {
                let mut iter = slots.iter().filter(|s| {
                    if subject {
                        compatible(s)
                    } else {
                        s.anchor.is_none()
                    }
                });
                let first = iter.next()?.sentence;
                Some((first, iter.next_back().map_or(first, |s| s.sentence)))
            };
            let (Some(subjects), Some(others)) = (extent(true), extent(false)) else {
                continue;
            };
            for s in slots {
                let here = (s.sentence, s.sentence);
                if (compatible(s) && others != here || s.anchor.is_none() && subjects != here)
                    && matches!(marks[s.index], None | Some(Evidence::Repeated))
                {
                    marks[s.index] = Some(Evidence::Invariant(agreement));
                }
            }
        }
    }
}

impl Anchor {
    // A plural, oblique or wrong-gender neighbour cannot replace a
    // singular subject. Conversely, protect typo alerts for a plausible
    // correction or an entire cluster of forms of one personal name.
    pub(super) fn permits(self, lex: &Lexicon, t: &Token, choices: &[String]) -> bool {
        let lower: Vec<_> = t.lower.chars().collect();
        let mut possible = false;
        let mut unanalysed = 0;
        let opposite = match self {
            Self::Fem => Some("NN:Name:Masc:"),
            Self::Masc => Some("NN:Name:Fem:"),
            _ => None,
        };
        let mut wrong_gender = true;
        let mut words = 0;
        let mut roots = HashMap::new();
        for s in choices
            .iter()
            .filter(|s| !s.contains(' ') && near(&lower, s))
        {
            let other: Vec<_> = s.chars().flat_map(char::to_lowercase).collect();
            if lower.len() == other.len()
                && lower.iter().zip(&other).filter(|(a, b)| a != b).count() != 1
                || lower.len() > other.len()
                    && (lower.windows(2).any(|w| w[0] == w[1])
                        || other == lower[..other.len()]
                            && matches!(lower[lower.len() - 2], 'у' | 'ю' | 'и' | 'е' | 'о'))
            {
                return false;
            }
            words += 1;
            let rs = lex.analyze(s);
            wrong_gender &= !rs.is_empty()
                && opposite.is_some_and(|prefix| rs.iter().all(|r| r.pos.starts_with(prefix)));
            let fits = rs.iter().any(|r| match self {
                Self::Masc => r.pos.ends_with(":Masc:Sin:Nom"),
                Self::Fem => r.pos.ends_with(":Fem:Sin:Nom"),
                Self::Present => r.pos.ends_with(":Sin:Nom"),
                Self::Recipient => r.pos.ends_with(":Sin:D"),
            });
            possible |= fits;
            unanalysed += usize::from(rs.is_empty());
            for (i, r) in rs.iter().enumerate() {
                if r.pos.starts_with("NN:Name:")
                    && !rs[..i]
                        .iter()
                        .any(|p| p.pos.starts_with("NN:Name:") && p.lemma == r.lemma)
                {
                    *roots.entry(r.lemma.clone()).or_insert(0usize) += 1;
                }
            }
        }
        if words == 0 {
            return !choices.iter().any(|s| near(&lower, s));
        }
        // Multiple inflections do not strengthen a competing name when
        // every reading of every candidate contradicts the subject's verb.
        if wrong_gender && roots.len() > 1 {
            return true;
        }
        // Several inflections of one underlying name do not constitute
        // multiple independent alternatives, even in another gender.
        // A lone suggestion without a POS analysis is inconclusive if
        // at least two other proposed repairs contradict the verb. Keep
        // the alert for a lone unknown, or a viable inflection.
        let unsupported = !possible
            && (unanalysed == 0
                || unanalysed == 1 && words >= 3 && lower.len() <= 6 && opposite.is_some());
        !roots.values().any(|n| *n >= 2 && n * 2 > words)
            && (unsupported || words >= 4 && lower.len() <= 6)
    }
}
