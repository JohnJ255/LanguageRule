//! Geographic complements not covered by title-like names. A local
//! "coast of X" or "на берегу X" does not license any later X, and
//! never changes the token's analysis for the grammar pass.
use super::entities::near;
use super::orthography::{name_case, noun_in};
use crate::Token;

fn joined(text: &str, a: &Token, b: &Token) -> bool {
    !a.last && !b.first && text.get(a.end..b.start) == Some(" ")
}

// A following definition can supply the geographic head, including at
// sentence start. Inspect one apposition/copula, determiner and adjective
// at most; never scan forward to an unrelated place elsewhere in the text.
fn definition(text: &str, phrase: &[Token], ru: bool) -> bool {
    let [name, link, rest @ ..] = phrase else {
        return false;
    };
    let comma = link.raw == "," && name.end == link.start && !link.first;
    if !(comma
        || joined(text, name, link)
            && if ru {
                matches!(link.raw, "—" | "–" | "-")
            } else {
                matches!(link.raw, "is" | "was")
            })
    {
        return false;
    }
    let Some(first) = rest.first().filter(|p| joined(text, link, p)) else {
        return false;
    };
    let start = if ru {
        usize::from(first.raw == "это")
    } else if matches!(first.raw, "a" | "an" | "the") {
        1
    } else {
        return false;
    };
    let Some(t) = rest.get(start) else {
        return false;
    };
    let pos = start + usize::from(t.has(if ru { "ADJ:Posit:" } else { "JJ" }));
    let Some(head) = rest.get(pos) else {
        return false;
    };
    if head.raw != head.lower || !rest[..=pos].windows(2).all(|w| joined(text, &w[0], &w[1])) {
        return false;
    }
    if ru {
        head.has("NN:Inanim:")
            && noun_in(
                head,
                &[
                    "город",
                    "посёлок",
                    "село",
                    "страна",
                    "столица",
                    "деревня",
                    "остров",
                    "река",
                    "озеро",
                    "гора",
                    "вулкан",
                    "порт",
                ],
            )
    } else {
        head.has("NN")
            && !head.has("NNS")
            && matches!(
                head.raw,
                "city"
                    | "town"
                    | "village"
                    | "island"
                    | "country"
                    | "river"
                    | "lake"
                    | "port"
                    | "volcano"
                    | "capital"
            )
    }
}

// A bare preposition is weak evidence: only verbs and nouns of travel
// which independently license a place as the endpoint are considered.
fn route(head: &Token, prep: &Token, ru: bool) -> bool {
    if ru {
        matches!(prep.raw, "из" | "в" | "до")
            && (noun_in(
                head,
                &[
                    "рейс",
                    "поездка",
                    "перелёт",
                    "перелет",
                    "путешествие",
                    "экспедиция",
                ],
            ) || head.readings.iter().any(|r| {
                r.pos.starts_with("VB:")
                    && matches!(
                        r.lemma.as_str(),
                        "прилететь"
                            | "вылететь"
                            | "приплыть"
                            | "отплыть"
                            | "приехать"
                            | "уехать"
                            | "прибыть"
                            | "переехать"
                    )
            }))
    } else {
        matches!(prep.raw, "to" | "from")
            && (noun_in(
                head,
                &["flight", "voyage", "journey", "trip", "ferry", "cruise"],
            ) || head.readings.iter().any(|r| {
                r.pos.starts_with("VB")
                    && matches!(
                        r.lemma.as_str(),
                        "fly" | "sail" | "travel" | "emigrate" | "immigrate"
                    )
            }))
    }
}

pub(super) fn local_place(
    text: &str,
    tokens: &[Token],
    i: usize,
    ru: bool,
    choices: &[String],
) -> bool {
    let t = &tokens[i];
    if !t.raw.starts_with(char::is_uppercase)
        || !t.original_readings().is_empty()
        || !(5..=40).contains(&t.raw.chars().count())
        || !name_case(t.raw, ru)
    {
        return false;
    }
    let joined = |a: &Token, b: &Token| joined(text, a, b);
    let before = i
        .checked_sub(1)
        .map(|j| &tokens[j])
        .filter(|p| joined(p, t));
    let earlier = before.and_then(|p| tokens.get(i.checked_sub(2)?).filter(|q| joined(q, p)));
    let left = before.is_some_and(|p| {
        if earlier.is_some_and(|q| route(q, p, ru)) {
            return true;
        }
        if ru {
            // Use the governing noun's lemma, not its inflection or the
            // spelling of the unknown dependent. Direction requires от.
            noun_in(
                p,
                &[
                    "берег",
                    "побережье",
                    "устье",
                    "исток",
                    "приток",
                    "верховье",
                    "склон",
                    "подножие",
                    "вершина",
                    "пролив",
                    "полуостров",
                    "лагуна",
                    "каньон",
                    "провинция",
                    "архипелаг",
                    "ледник",
                    "озеро",
                    "река",
                    "гора",
                    "водопад",
                    "вулкан",
                    "месторождение",
                    "аэропорт",
                    "заповедник",
                    "водохранилище",
                    "полустанок",
                ],
            ) || p.raw == "от"
                && earlier.is_some_and(|q| {
                    matches!(q.raw, "северу" | "югу" | "западу" | "востоку")
                        && i >= 3
                        && tokens[i - 3].lower == "к"
                        && joined(&tokens[i - 3], q)
                })
        } else {
            matches!(p.raw, "Lake" | "Mount" | "Cape" | "River")
                || p.raw == "of"
                    && earlier.is_some_and(|q| {
                        matches!(q.lower.as_str(), "north" | "south" | "east" | "west")
                            || noun_in(
                                q,
                                &[
                                    "coast",
                                    "shore",
                                    "summit",
                                    "foothill",
                                    "outskirts",
                                    "port",
                                    "province",
                                    "island",
                                    "peninsula",
                                    "county",
                                    "strait",
                                    "bay",
                                    "gulf",
                                    "village",
                                    "city",
                                    "town",
                                    "capital",
                                ],
                            )
                    })
        }
    });
    let right = !ru
        && tokens.get(i + 1).is_some_and(|n| {
            joined(t, n)
                && (matches!(
                    n.raw,
                    "Strait"
                        | "Peninsula"
                        | "Archipelago"
                        | "Canyon"
                        | "Glacier"
                        | "Lagoon"
                        | "River"
                        | "Bay"
                        | "Creek"
                        | "Island"
                        | "Lake"
                        | "Valley"
                        | "Airport"
                ) || (matches!(n.raw, "volcano" | "glacier" | "archipelago" | "peninsula")
                    && before
                        .is_some_and(|p| p.lower == "the" || matches!(p.raw, "La" | "El" | "Le"))))
        });
    if !left && !right && !definition(text, &tokens[i..], ru) {
        return false;
    }
    let lower: Vec<_> = t.lower.chars().collect();
    choices.iter().all(|s| {
        // Arbitrary dictionary splits of one long name are common.
        // One real letter edit, including a swap, still needs review.
        !near(&lower, s)
            || lower.len() >= 7
                && s.split_once(' ').is_some_and(|(a, b)| {
                    (a.chars().count() >= 3
                        || ru
                            && lower.len() >= 8
                            && a.chars().count() == 2
                            && choices.iter().filter(|s| !s.contains(' ')).count() >= 2)
                        && b.chars().count() >= 3
                        && t.raw.strip_prefix(a) == Some(b)
                })
    })
}
