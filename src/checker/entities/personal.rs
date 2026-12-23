//! Personal-name frames with evidence outside the two capitalized tokens.
//! Inspect proposed lemmas as well as surface forms: a case ending can hide
//! a one-letter error from the ordinary spelling-distance check.
use super::{
    distant, frames::Frame, name_anchor, name_case, near, noun_in, spaced, Lexicon, Token,
};

#[derive(Clone, Copy)]
pub(super) enum Slot {
    Declined {
        ending: &'static str,
        attribution: bool,
    },
    Role,
    Performer,
    Compared,
    Subject {
        female: bool,
    },
}

pub(super) fn slot(text: &str, ts: &[Token], i: usize, ru: bool) -> Option<Slot> {
    let t = &ts[i];
    let prev = i
        .checked_sub(1)
        .filter(|&j| spaced(text, &ts[j..=i]))
        .map(|j| &ts[j]);
    if ru {
        if let Some(p) = prev {
            if name_anchor(p, true) {
                for (case, ending) in [
                    ("NN:Name:Masc:Sin:R", "а"),
                    ("NN:Name:Masc:Sin:V", "а"),
                    ("NN:Name:Masc:Sin:D", "у"),
                    ("NN:Name:Masc:Sin:T", "ом"),
                    ("NN:Name:Masc:Sin:P", "е"),
                ] {
                    if t.raw.ends_with(ending) && p.has(case) {
                        return Some(Slot::Declined {
                            ending,
                            attribution: false,
                        });
                    }
                }
            }
            if t.raw.ends_with('а')
                && noun_in(p, &["музей", "галерея", "выставка"])
                && ts.get(i + 2).is_some_and(|place| {
                    ts[i + 1].raw == "в"
                        && name_case(place.raw, true)
                        && place.readings.iter().any(|r| r.pos.ends_with(":Sin:P"))
                        && spaced(text, &ts[i..=i + 2])
                })
            {
                return Some(Slot::Declined {
                    ending: "а",
                    attribution: true,
                });
            }
        }
    } else if i >= 2
        && prev.is_some_and(|p| name_anchor(p, false))
        && ts.get(i + 1).is_some_and(|v| v.has("VBG"))
        && ts[i - 2].readings.iter().any(|r| {
            r.pos.starts_with("VB")
                && matches!(
                    r.lemma.as_str(),
                    "see" | "hear" | "watch" | "notice" | "observe"
                )
        })
        && spaced(text, &ts[i - 2..=i + 1])
    {
        return Some(Slot::Performer);
    }
    // Only test the two possible positions of this token. Don't search
    // backwards over punctuation or through a longer run of capitals.
    [Some(i), i.checked_sub(1)]
        .into_iter()
        .flatten()
        .find_map(|j| pair(text, ts, j, ru, j == i))
}

fn pair(text: &str, ts: &[Token], j: usize, ru: bool, first: bool) -> Option<Slot> {
    let b = ts.get(j + 1)?;
    let a = &ts[j];
    // A title or a profession must not displace the stronger surname
    // check after an attested given name. Declension is checked in slot()
    // before entering this branch, including errors hidden by an ending.
    if !first && name_anchor(a, ru) {
        return None;
    }
    if !spaced(text, &ts[j..=j + 1])
        || ![a, b]
            .iter()
            .all(|n| name_case(n.raw, ru) && (3..=40).contains(&n.raw.chars().count()))
    {
        return None;
    }
    let nominal = |n: &Token| n.original_readings().is_empty() || name_anchor(n, ru);
    if !nominal(a) {
        return None;
    }
    let head = j
        .checked_sub(1)
        .filter(|&k| spaced(text, &ts[k..=j]))
        .map(|k| &ts[k]);
    let tail = ts.get(j + 2).filter(|_| spaced(text, &ts[j + 1..=j + 2]));
    if ru
        && tail.is_some_and(|n| matches!(n.raw, "—" | "–" | "-"))
        && (j == 0 || a.first || matches!(ts[j - 1].raw, "," | ":" | "«" | "—"))
        && (nominal(b) || b.readings.iter().all(|r| r.pos.starts_with("NN:Inanim:")))
    {
        let female = human_predicate(text, &ts[j + 2..])?;
        return Some(if first {
            Slot::Subject { female }
        } else {
            Slot::Role
        });
    }
    if !nominal(b) {
        return None;
    }
    let head = head?;
    if ru
        && head.raw == "на"
        && j >= 2
        && spaced(text, &ts[j - 2..j])
        && ts[j - 2]
            .readings
            .iter()
            .any(|r| r.lemma == "похожий" && r.pos.starts_with("ADJ:Short:"))
        && a.raw.ends_with(['а', 'я'])
        && b.raw.ends_with(['у', 'ю'])
        && a.original_readings().is_empty()
        && b.original_readings().is_empty()
    {
        return Some(Slot::Compared);
    }
    let profession = if ru {
        head.has("NN:Anim:")
            && noun_in(
                head,
                &[
                    "историк",
                    "журналист",
                    "писатель",
                    "художник",
                    "композитор",
                    "поэт",
                    "актёр",
                    "актриса",
                    "режиссёр",
                    "музыкант",
                    "певец",
                    "певица",
                    "архитектор",
                    "переводчик",
                ],
            )
    } else {
        head.raw == head.lower
            && !head.has("NNS")
            && noun_in(
                head,
                &[
                    "historian",
                    "journalist",
                    "author",
                    "writer",
                    "artist",
                    "composer",
                    "poet",
                    "actor",
                    "actress",
                    "director",
                    "musician",
                    "singer",
                    "architect",
                    "translator",
                    "organizer",
                ],
            )
    };
    (profession && tail.is_none_or(|n| !n.raw.starts_with(char::is_uppercase)))
        .then_some(Slot::Role)
}

// "A B — певица" and "A B — одна из лучших певиц" require different
// number and case on the predicate. A dash followed by a title is not enough.
fn human_predicate(text: &str, ts: &[Token]) -> Option<bool> {
    let mut j = 1;
    let group = matches!(ts.get(j)?.raw, "один" | "одна") && ts.get(j + 1)?.raw == "из";
    if group {
        j += 2;
    }
    let case = if group { ":PL:R" } else { ":Sin:Nom" };
    if ts
        .get(j)?
        .readings
        .iter()
        .any(|r| r.pos.starts_with("ADJ:") && r.pos.ends_with(if group { case } else { ":Nom" }))
    {
        j += 1;
    }
    let n = ts.get(j)?;
    if n.raw != n.lower || !spaced(text, &ts[..=j]) {
        return None;
    }
    n.readings.iter().find_map(|r| {
        (r.pos.starts_with("NN:Anim:") && r.pos.ends_with(case)).then(|| r.pos.contains(":Fem:"))
    })
}

impl Slot {
    pub(super) fn permits(self, lex: &Lexicon, t: &Token, choices: &[String]) -> bool {
        if let Self::Declined {
            ending,
            attribution,
        } = self
        {
            let Some(stem) = t.raw.strip_suffix(ending) else {
                return false;
            };
            let lower: Vec<_> = stem.chars().flat_map(char::to_lowercase).collect();
            if !choices.iter().any(|s| s == stem) {
                return !attribution
                    && !choices.iter().any(|s| near(&lower, s))
                    && Frame::Surname.permits(lex, t, choices);
            }
            // The speller can know a foreign name for which the tagger has
            // no paradigm. Require a complete consonant-final lemma and
            // reject common nouns, changed stems and overlapping repairs.
            let word: Vec<_> = t.lower.chars().collect();
            return lower.len() >= 5
                && stem.ends_with(|c| "бвгджзклмнпрстфхцчшщ".contains(c))
                && lex
                    .analyze(stem)
                    .iter()
                    .all(|r| r.pos.starts_with("NN:Fam") || r.pos.starts_with("NN:Name"))
                && choices.iter().all(|s| {
                    let same_stem = s.strip_prefix(stem).is_some_and(|rest| {
                        matches!(rest, "" | "а" | "у" | "ом" | "е" | "ы" | "и")
                            || rest.strip_prefix(' ') == Some(ending)
                    });
                    same_stem || !near(&word, s) && !near(&lower, s)
                });
        }
        if distant(t.raw, choices) {
            return true;
        }
        let lower: Vec<_> = t.lower.chars().collect();
        let mut alternatives = 0;
        for s in choices.iter().filter(|s| near(&lower, s)) {
            if matches!(self, Self::Role) {
                return false;
            }
            let word: Vec<_> = s.chars().flat_map(char::to_lowercase).collect();
            if word.len() == lower.len()
                && word.iter().zip(&lower).filter(|(x, y)| x != y).count() != 1
                || word.len() < lower.len() && lower.windows(2).any(|p| p[0] == p[1])
            {
                return false;
            }
            if s.contains(' ') && matches!(self, Self::Compared) {
                continue;
            }
            let rs = lex.analyze(s);
            if rs.is_empty() {
                return false;
            }
            let incompatible = match self {
                Self::Performer => {
                    word.len() <= lower.len()
                        && t.raw.ends_with('s')
                        && rs.iter().any(|r| r.pos == "NNS")
                        && rs.iter().all(|r| matches!(r.pos.as_str(), "NNS" | "VBZ"))
                }
                Self::Subject { female } => {
                    let ending = if female {
                        ":Fem:Sin:Nom"
                    } else {
                        ":Masc:Sin:Nom"
                    };
                    rs.iter()
                        .all(|r| r.pos.starts_with("NN:") && !r.pos.ends_with(ending))
                }
                Self::Compared => {
                    word.len() <= lower.len()
                        && rs.iter().all(|r| {
                            r.pos.starts_with("NN:")
                                && !r.pos.ends_with(":Masc:Sin:V")
                                && !r.pos.starts_with("NN:Fam:Fem:Sin:V")
                        })
                }
                _ => return false,
            };
            if !incompatible {
                return false;
            }
            alternatives += 1;
        }
        alternatives >= 2
            || matches!(self, Self::Compared)
                && alternatives == 1
                && choices.iter().all(|s| {
                    lex.analyze(s)
                        .iter()
                        .all(|r| r.pos.starts_with("NN:Inanim:"))
                })
    }
}
