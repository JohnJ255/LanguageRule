//! Add a second layer of groups without erasing the local POS chunks.
//! Use compatible readings of the entire phrase, never separate votes
//! for case, number and gender.
use super::{Language, Token};

fn nominal(modifiers: &[Token], head: &Token) -> Option<bool> {
    if head.has("VB:") || head.has("ADJ:") || !head.space {
        return None;
    }
    let mut plural = None;
    for reading in &head.readings {
        if !reading.pos.starts_with("NN:Inanim:") && !reading.pos.starts_with("NN:Anim:") {
            continue;
        }
        let mut fields = reading.pos.rsplit(':');
        let (Some(case), Some(number), Some(gender)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let feature = match number {
            "PL" => "PL",
            "Sin" => gender,
            _ => continue,
        };
        if modifiers.iter().all(|t| {
            t.readings.iter().any(|r| {
                let mut tag = r.pos.split(':');
                tag.next() == Some("ADJ")
                    && matches!(tag.next(), Some("Posit" | "MPR"))
                    && tag.next() == Some(feature)
                    && tag.next() == Some(case)
            })
        }) {
            if plural.is_some_and(|p| p != (number == "PL")) {
                return None;
            }
            plural = Some(number == "PL");
        }
    }
    plural
}

fn russian(ts: &mut [Token]) {
    let mut i = 0;
    while i < ts.len() {
        let n = ts[i..]
            .iter()
            .take(4)
            .take_while(|t| t.has("ADJ:Posit:") || t.has("ADJ:MPR:"))
            .count();
        if n == 0 || i + n == ts.len() {
            i += 1;
            continue;
        }
        if let Some(plural) = nominal(&ts[i..i + n], &ts[i + n]) {
            let (first, inside, end) = if plural {
                ("B-NP-plural", "I-NP-plural", "E-NP-plural")
            } else {
                ("B-NP-singular", "I-NP-singular", "E-NP-singular")
            };
            ts[i].chunks.push(first);
            for t in &mut ts[i + 1..=i + n] {
                t.chunks.push(inside);
            }
            ts[i + n].chunks.push(end);
            i += n + 1;
        } else {
            i += 1;
        }
    }
}

fn english(ts: &mut [Token]) {
    // A separated perfect tense is one verb group. Do not attach an
    // object or a following, independently finite verb to this group.
    for i in 2..ts.len() {
        if matches!(ts[i - 2].lower.as_str(), "have" | "has" | "had")
            && ts[i - 2]
                .chunks
                .iter()
                .any(|c| matches!(*c, "B-VP" | "I-VP"))
            && ts[i - 1].chunks.contains(&"B-ADVP")
            && ts[i].chunks.contains(&"B-VP")
            && ts[i].has("VBN")
            && ts[i].readings.iter().all(|r| r.pos == "VBN")
        {
            ts[i - 1].chunks.push("I-VP");
            ts[i].chunks.retain(|c| *c != "B-VP");
            ts[i].chunks.push("I-VP");
        }
    }
}

pub(super) fn annotate(tokens: &mut [Token], lang: Language) {
    for ts in tokens.split_inclusive_mut(|t| t.last) {
        match lang {
            Language::Russian => russian(ts),
            Language::English => english(ts),
            Language::Text => return,
        }
    }
}
