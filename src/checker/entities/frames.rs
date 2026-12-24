//! Single-occurrence frames. The anchors are syntactic, not a list of
//! accepted surnames. Never transfer a decision to another spelling slot.
use super::{
    distant, locative, name_anchor, name_case, near, noun_in, personal, place_before, spaced,
    title_before, Evidence, Language, Lexicon, Token,
};

#[derive(Clone, Copy)]
pub(super) enum Frame {
    Particle,
    Household,
    Family,
    Qualified,
    Surname,
    Person(personal::Slot),
    Introduction,
    ObliqueTitle,
}

pub(super) fn mark(text: &str, ts: &[Token], ru: bool, marks: &mut [Option<Evidence>]) {
    for (i, t) in ts.iter().enumerate() {
        if !ru
            && matches!(t.raw, "de" | "del" | "van" | "von" | "da" | "di")
            && i > 0
            && i + 1 < ts.len()
            && name_anchor(&ts[i - 1], false)
            && name_anchor(&ts[i + 1], false)
            && spaced(text, &ts[i - 1..=i + 1])
        {
            marks[i] = Some(Evidence::Local(Frame::Particle));
            continue;
        }
        if !t.original_readings().is_empty()
            || !t.raw.starts_with(char::is_uppercase)
            || !(3..=40).contains(&t.raw.chars().count())
            || !name_case(t.raw, ru)
        {
            continue;
        }
        if ru && introduced(text, ts, i) {
            marks[i] = Some(Evidence::Local(Frame::Introduction));
            marks[i + 1] = Some(Evidence::Local(Frame::Introduction));
            continue;
        }
        if t.raw.chars().count() < 4 {
            continue;
        }
        let prev = i
            .checked_sub(1)
            .filter(|&p| spaced(text, &ts[p..=i]))
            .map(|p| &ts[p]);
        let next = ts.get(i + 1).filter(|_| spaced(text, &ts[i..=i + 1]));
        let frame = if let Some(slot) = personal::slot(text, ts, i, ru) {
            Frame::Person(slot)
        } else if ru {
            if listed(text, ts, i) || relation(text, ts, i) {
                Frame::Qualified
            } else if prev.is_some_and(|p| p.has("NN:Name:") && name_anchor(p, true)) {
                Frame::Surname
            } else if t.raw.ends_with(['и', 'у', 'о', 'э', 'е', 'ю'])
                && prev.is_some_and(|p| {
                    title_before(p, None, true)
                        && p.readings
                            .iter()
                            .any(|r| r.pos.ends_with(":Sin:T") || r.pos.ends_with(":Sin:D"))
                })
            {
                Frame::ObliqueTitle
            } else {
                continue;
            }
        } else if prev.is_some_and(|p| p.lower == "the") && next.is_some_and(|n| n.raw == "family")
        {
            Frame::Family
        } else if prev.is_some_and(|p| p.lower == "the") && t.raw.ends_with('s') {
            Frame::Household
        } else if owner(text, ts, i).is_some()
            || prev.is_some_and(|p| p.raw == "genus" && p.has("NN"))
            || prev.is_some_and(|p| p.lower == "the")
                && next.is_some_and(|n| {
                    matches!(n.raw, "Front" | "Alliance" | "Party" | "Union" | "Movement")
                })
            || coordinated(text, ts, i)
            || prev.is_some_and(locative)
                && next.is_some_and(|n| n.raw == "for")
                && ts.get(i + 2).is_some_and(|n| {
                    noun_in(n, &["holiday", "vacation"]) && spaced(text, &ts[i + 1..=i + 2])
                })
        {
            Frame::Qualified
        } else if t.raw.len() == 4
            && t.raw.is_ascii()
            && prev.is_some_and(|p| name_anchor(p, false))
            && matches!(marks[i], Some(Evidence::FullName))
        {
            Frame::Surname
        } else {
            continue;
        };
        if matches!(
            marks[i],
            None | Some(Evidence::Personal | Evidence::FullName | Evidence::Title)
        ) {
            marks[i] = Some(Evidence::Local(frame));
        }
    }
}

// Two coordinated two-part names at the start of a subject: require at
// least one dictionary anchor in the other pair, never a list of unknowns.
fn coordinated(text: &str, ts: &[Token], i: usize) -> bool {
    let start = if ts[i].first {
        i
    } else if i > 0 && ts[i - 1].first {
        i - 1
    } else {
        return false;
    };
    matches!(&ts[start..],[a,b,and,c,d,..] if and.raw=="and"
        && [a,b,c,d].iter().all(|n|name_case(n.raw,false) && n.raw.len()>=4
           && (n.original_readings().is_empty()||name_anchor(n,false)))
        && (name_anchor(c,false)||name_anchor(d,false))
        && spaced(text,&ts[start..=start+4]))
}

// The caller checks the possessive and its bare stem separately, so a
// misspelling cannot disappear simply because it carries an apostrophe.
pub(super) fn owner<'a>(text: &str, ts: &[Token<'a>], i: usize) -> Option<&'a str> {
    let [given, last, head, ..] = &ts[i..] else {
        return None;
    };
    let stem = last
        .raw
        .strip_suffix("'s")
        .or_else(|| last.raw.strip_suffix("’s"))?;
    if !given.original_readings().is_empty()
        || !last.original_readings().is_empty()
        || ![given.raw, stem]
            .iter()
            .all(|s| (5..=40).contains(&s.chars().count()) && name_case(s, false))
        || !spaced(text, &ts[i..=i + 2])
    {
        return None;
    }
    let noun = |n: &Token| n.raw == n.lower && n.has("NN") && !n.has("NNP");
    (noun(head)
        || head.has("JJ")
            && ts
                .get(i + 3)
                .is_some_and(|n| noun(n) && spaced(text, &ts[i + 2..=i + 3])))
    .then_some(stem)
}

fn relation(text: &str, ts: &[Token], i: usize) -> bool {
    i >= 2
        && ts[i - 2].has("ADJ:MPR:")
        && ts[i - 1].has("NN:Anim:")
        && noun_in(
            &ts[i - 1],
            &[
                "друг",
                "подруга",
                "брат",
                "сестра",
                "коллега",
                "сын",
                "дочь",
                "муж",
                "жена",
            ],
        )
        && spaced(text, &ts[i - 2..=i])
}

fn introduced(text: &str, ts: &[Token], i: usize) -> bool {
    i >= 2
        && ts[i - 1].raw == "зовут"
        && matches!(ts[i - 2].lower.as_str(), "меня" | "его" | "её" | "ее")
        && ts.get(i + 1).is_some_and(|n| {
            n.original_readings().is_empty()
                && (5..=40).contains(&n.raw.chars().count())
                && name_case(n.raw, true)
                && n.raw.ends_with(['и', 'у', 'о', 'э', 'е', 'ю'])
        })
        && spaced(text, &ts[i - 2..=i + 1])
}

// Follow a short, uninterrupted enumeration back to an explicit plural
// geographic head. An arbitrary run of capitals is not a gazetteer.
fn listed(text: &str, ts: &[Token], i: usize) -> bool {
    let mut j = i;
    for _ in 0..24 {
        if j < 2 || !spaced(text, &ts[j - 1..=j]) {
            break;
        }
        let sep = &ts[j - 1];
        let item = &ts[j - 2];
        if !(name_case(item.raw, true)
            && item.raw.chars().count() >= 3
            && (sep.raw == "," && item.end == sep.start
                || sep.raw == "и" && spaced(text, &ts[j - 2..j])))
        {
            break;
        }
        j -= 2;
    }
    if j == i || j == 0 || !spaced(text, &ts[j - 1..=j]) {
        return false;
    }
    if ts[j - 1].raw == "это" {
        j -= 1;
        if j == 0 || !spaced(text, &ts[j - 1..=j]) {
            return false;
        }
    }
    match ts[j - 1].raw {
        ":" if j >= 2 && ts[j - 2].end == ts[j - 1].start => j -= 1,
        "-" | "—" | "–" if j >= 2 && spaced(text, &ts[j - 2..j]) => j -= 1,
        _ => {}
    }
    let head = &ts[j - 1];
    place_before(head, None, true) && head.readings.iter().any(|r| r.pos.contains(":PL:"))
}

impl Frame {
    pub(super) fn permits(self, lex: &Lexicon, t: &Token, choices: &[String]) -> bool {
        if let Self::Person(slot) = self {
            return slot.permits(lex, t, choices);
        }
        if matches!(self, Self::Particle) {
            return true;
        }
        if matches!(self, Self::Household) {
            // Require the exact singular form, not merely a nearby name.
            return t.raw.strip_suffix('s').is_some_and(|stem| {
                stem.len() >= 5
                    && !stem.ends_with('s')
                    && choices.iter().any(|s| s == stem)
                    && lex.analyze(stem).iter().any(|r| r.pos == "NNP")
                    && choices
                        .iter()
                        .all(|s| s == stem || !near(&t.lower.chars().collect::<Vec<_>>(), s))
            });
        }
        if distant(t.raw, choices) {
            return true;
        }
        if matches!(self, Self::Qualified) {
            return false;
        }
        let lower = t.lower.chars().collect::<Vec<_>>();
        let close = choices.iter().filter(|s| near(&lower, s));
        if matches!(self, Self::Family) {
            // A surname can also contain a shorter surname after its
            // initial. Require a family context and several distinct names
            // with the same long ending. Never discount a repeated initial,
            // a change inside the name or a competing close spelling.
            if !t.raw.is_ascii()
                || lower.len() < 7
                || lower[0] == lower[1]
                || !close
                    .clone()
                    .all(|s| t.lower[1..] == s.to_ascii_lowercase())
            {
                return false;
            }
            let suffix = &t.raw[t.raw.len() - 5..];
            return choices
                .iter()
                .filter(|s| {
                    s.ends_with(suffix)
                        && !s.starts_with(&t.raw[..1])
                        && lex.analyze(s).iter().any(|r| r.pos == "NNP")
                })
                .take(3)
                .count()
                == 3;
        }
        if lex.lang == Language::English {
            // Short surnames can attract many common dictionary words.
            // One nearby proper name, a swap or a missing letter wins.
            return close.clone().count() >= 3
                && close.clone().all(|s| {
                    let rs = lex.analyze(s);
                    s.len() <= lower.len()
                        && !s.contains(' ')
                        && (s.len() < lower.len()
                            || s.to_lowercase()
                                .chars()
                                .zip(&lower)
                                .filter(|(a, b)| a != *b)
                                .count()
                                == 1)
                        && !rs.is_empty()
                        && rs
                            .iter()
                            .all(|r| matches!(r.pos.as_str(), "NN" | "NNS" | "JJ"))
                });
        }
        if close.clone().count() < 3 {
            return false;
        }
        let mut competing = 0;
        for s in close {
            let other = s.to_lowercase();
            let len = other.chars().count();
            // Don't license transpositions, an extra copy of a letter
            // or the omission of a letter inside a longer known name.
            if len == lower.len() && other.chars().zip(&lower).filter(|(a, b)| a != *b).count() != 1
                || len < lower.len() && lower.windows(2).any(|p| p[0] == p[1])
                || len > lower.len()
                    && !other.starts_with(&t.lower)
                    && !s.contains(' ')
                    && !(matches!(self, Self::Introduction)
                        && lower.len() == 3
                        && t.raw.contains('э'))
            {
                return false;
            }
            let rs = lex.analyze(s);
            let personal = rs
                .iter()
                .any(|r| r.pos.starts_with("NN:Fam") || r.pos.starts_with("NN:Name"));
            match self {
                Self::ObliqueTitle
                    if rs
                        .iter()
                        .any(|r| r.pos.ends_with(":Sin:T") || r.pos.ends_with(":Sin:D")) =>
                {
                    return false
                }
                Self::Surname if personal => {
                    if !other.starts_with(lower[0]) && len == lower.len() {
                        competing += 1;
                    } else if len < lower.len() {
                        return false;
                    }
                }
                _ => {}
            }
        }
        match self {
            Self::Introduction => lower.len() >= 5 || t.raw.contains('э'),
            Self::ObliqueTitle => true,
            Self::Surname => competing >= 2,
            _ => false,
        }
    }
}
