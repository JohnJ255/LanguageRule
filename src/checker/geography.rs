//! Geographic complements not covered by title-like names. A local
//! "coast of X" or "на берегу X" does not license any later X, and
//! never changes the token's analysis for the grammar pass.
use super::entities::near;
use super::orthography::{name_case, noun_in};
use crate::{Language, Lexicon, Token};

fn joined(text: &str, a: &Token, b: &Token) -> bool {
    !a.last && !b.first && text.get(a.end..b.start) == Some(" ")
}

// A following definition can supply the geographic head, including at
// sentence start. Inspect one apposition/copula and up to two adjectives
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
    // An English geographical noun may also have a JJ reading. Test
    // each head before skipping a modifier (including a superlative).
    for pos in start..=start + 2 {
        let Some(head) = rest.get(pos) else {
            return false;
        };
        if head.raw != head.lower || pos > 0 && !joined(text, &rest[pos - 1], head) {
            return false;
        }
        if geographic_head(head, ru) {
            return true;
        }
        if !head.has(if ru { "ADJ:" } else { "JJ" }) {
            return false;
        }
    }
    false
}

fn geographic_head(head: &Token, ru: bool) -> bool {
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
                    "полуостров",
                    "пролив",
                    "водопад",
                    "архипелаг",
                    "курорт",
                    "штат",
                    "регион",
                    "провинция",
                    "планета",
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
                    | "peninsula"
                    | "archipelago"
                    | "resort"
                    | "province"
                    | "region"
                    | "planet"
            )
    }
}

// A bare preposition is weak evidence: only verbs and nouns of travel
// which independently license a place as the endpoint are considered.
fn route(head: &Token, prep: &Token, ru: bool) -> bool {
    if ru {
        matches!(prep.raw, "из" | "в" | "до" | "на")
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
                            | "отправиться"
                            | "вернуться"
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
                        "fly"
                            | "sail"
                            | "travel"
                            | "emigrate"
                            | "immigrate"
                            | "hurry"
                            | "return"
                            | "move"
                    )
            }))
    }
}

pub(super) fn local_place(
    text: &str,
    tokens: &[Token],
    i: usize,
    lex: &Lexicon,
    choices: &[String],
) -> bool {
    let ru = lex.lang == Language::Russian;
    let t = &tokens[i];
    if !t.raw.starts_with(char::is_uppercase)
        || !t.original_readings().is_empty()
        || !(4..=40).contains(&t.raw.chars().count())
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
    // An explicit geographic relation can license even a short island
    // name. A bare preposition or adjective cannot.
    let language = ru
        && before.is_some_and(|p| matches!(p.raw, "на" | "в"))
        && earlier.is_some_and(|q| noun_in(q, &["язык", "население", "климат", "столица"]));
    if t.raw.chars().count() == 4 && !language {
        return false;
    }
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
                    "окраина",
                    "столица",
                    "пригород",
                    "окрестность",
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
    let park = !ru
        && tokens.get(i + 2).is_some_and(|n| {
            matches!(
                tokens[i + 1].raw,
                "National" | "State" | "Provincial" | "Regional"
            ) && matches!(n.raw, "Park" | "Forest" | "Reserve")
                && joined(&tokens[i + 1], n)
        });
    let right = !ru
        && tokens.get(i + 1).is_some_and(|n| {
            joined(t, n)
                && (park
                    || matches!(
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
                    )
                    || (matches!(n.raw, "volcano" | "glacier" | "archipelago" | "peninsula")
                        && before.is_some_and(|p| {
                            p.lower == "the" || matches!(p.raw, "La" | "El" | "Le")
                        })))
        });
    // A bare preposition remains insufficient. Look for a verb of
    // location on either side. The syntactic scope ends at the next
    // token: no skipping across punctuation, clauses or line breaks.
    let located = before.is_some_and(|p| {
        if ru {
            matches!(p.lower.as_str(), "в" | "на")
                && (earlier.is_some_and(|q| {
                    q.readings.iter().any(|r| {
                        r.pos.starts_with("VB:")
                            && matches!(
                                r.lemma.as_str(),
                                "бывать" | "побывать" | "проживать" | "гостить" | "жить"
                            )
                    }) || matches!(
                        q.lower.as_str(),
                        "расположен"
                            | "расположена"
                            | "расположены"
                            | "расположено"
                            | "находится"
                            | "находятся"
                            | "родился"
                            | "родилась"
                            | "родились"
                            | "вырос"
                            | "выросла"
                            | "выросли"
                            | "был"
                            | "была"
                            | "были"
                    )
                }) || tokens.get(i + 1).is_some_and(|v| {
                    joined(t, v)
                        && matches!(
                            v.raw,
                            "есть"
                                | "находится"
                                | "находятся"
                                | "расположен"
                                | "расположено"
                                | "расположена"
                                | "расположены"
                                | "живут"
                                | "родился"
                                | "родилась"
                                | "родились"
                                | "произошло"
                                | "произошёл"
                                | "произошла"
                                | "произошли"
                                | "случилось"
                        )
                }))
        } else {
            matches!(p.raw, "in" | "near" | "on")
                && earlier.is_some_and(|q| {
                    q.readings.iter().any(|r| {
                        r.pos.starts_with("VB")
                            && matches!(r.lemma.as_str(), "settle" | "live" | "reside")
                    }) || matches!(q.lower.as_str(), "born" | "located" | "based")
                })
        }
    });
    // Accept a destination after a qualified route, but never across
    // punctuation or a newline. Bare "to X" and "в X" are insufficient.
    let endpoint = i >= 4
        && tokens[i - 4..=i].windows(2).all(|w| joined(&w[0], &w[1]))
        && route(&tokens[i - 4], &tokens[i - 3], ru)
        && name_case(tokens[i - 2].raw, ru)
        && matches!(
            (ru, tokens[i - 3].raw, tokens[i - 1].raw),
            (true, "из", "в" | "до") | (false, "from", "to")
        );
    let list = ru
        && i >= 3
        && tokens[i - 3..=i].windows(2).all(|w| joined(&w[0], &w[1]))
        && matches!(tokens[i - 3].lower.as_str(), "в" | "из")
        && name_case(tokens[i - 2].raw, true)
        && tokens[i - 1].raw == "и"
        && tokens[i - 2].raw.ends_with('е')
        && t.raw.ends_with('е');
    let region =
        !ru && before.is_some_and(|p| {
            matches!(p.lower.as_str(), "visited" | "visit" | "visits") || locative_preposition(p)
        }) && matches!(&tokens[i+1..],[comma,country,..] if comma.raw=="," && comma.start==t.end
            && joined(comma,country) && country.has("NNP") && name_case(country.raw,false));
    let local = ru
        && before.is_some_and(|p| p.raw == "в")
        && earlier
            .is_some_and(|q| noun_in(q, &["дорога", "вокзал", "аэропорт", "метро", "набережная"]));
    if !language
        && !local
        && !left
        && !right
        && !located
        && !endpoint
        && !list
        && !region
        && !definition(text, &tokens[i..], ru)
    {
        return false;
    }
    let lower: Vec<_> = t.lower.chars().collect();
    // A common noun with one substitution is weak evidence against a
    // birthplace followed by a region. Never overrule a close name,
    // transposition, insertion or omission.
    if !ru
        && located
        && matches!(&tokens[i+1..],[comma,place,..]
        if comma.raw=="," && comma.start==t.end && joined(comma,place) && place.has("NNP"))
        && choices.iter().all(|s| {
            !near(&lower, s)
                || s.chars().count() == lower.len()
                    && s.to_lowercase()
                        .chars()
                        .zip(&lower)
                        .filter(|(a, b)| a != *b)
                        .count()
                        == 1
                    && !lex.analyze(s).iter().any(|r| r.pos == "NNP")
        })
    {
        return true;
    }
    // A typo in an explicitly dotted name may be two edits away from
    // an undotted dictionary form. Compare the undotted spelling too;
    // it may block immunity but never grants it.
    if ru && t.lower.contains('ё') {
        let plain = t.lower.replace('ё', "е").chars().collect::<Vec<_>>();
        if choices.iter().any(|s| !s.contains(' ') && near(&plain, s)) {
            return false;
        }
    }
    // An unknown park name may attract several common nouns, each
    // obtained by inserting a different letter. No such exception for a
    // proper place candidate, a unique omission, or a transposition.
    if park
        && right
        && choices.len() >= 2
        && t.raw.is_ascii()
        && choices.iter().all(|s| {
            if !s.is_ascii() || !near(&lower, s) || s.len() != t.raw.len() + 1 {
                return false;
            }
            let readings = lex.analyze(s);
            !readings.is_empty()
                && readings
                    .iter()
                    .all(|r| matches!(r.pos.as_str(), "NN" | "NN:U" | "NN:UN"))
        })
    {
        return true;
    }
    let governed = (ru && (located || list || endpoint || left || local))
        .then(|| {
            before.map(|p| {
                if list {
                    tokens[i - 3].lower.as_str()
                } else {
                    p.lower.as_str()
                }
            })
        })
        .flatten();
    // An omitted, transposed or extra letter in an oblique name can
    // place the nominative candidate two edits away. Project candidates
    // onto the governed case before asking whether an edit is plausible.
    // This guard can veto a spelling exception but never supplies a fix.
    if let Some(prep) = governed {
        for candidate in choices.iter().filter(|s| name_case(s, true)) {
            let projected = if let Some(stem) = candidate.strip_suffix('а') {
                match prep {
                    "в" | "на" if endpoint => format!("{stem}у"),
                    "в" | "на" => format!("{stem}е"),
                    "из" | "до" if stem.ends_with(['г', 'к', 'х', 'ж', 'ш', 'ч', 'щ']) =>
                    {
                        format!("{stem}и")
                    }
                    "из" | "до" => format!("{stem}ы"),
                    _ => continue,
                }
            } else if matches!(prep, "в" | "на") && !endpoint && candidate.ends_with('ь') {
                format!("{}е", candidate.trim_end_matches('ь'))
            } else if matches!(prep, "в" | "на")
                && !endpoint
                && !candidate.ends_with([
                    'а', 'е', 'ё', 'и', 'о', 'у', 'ы', 'э', 'ю', 'я', 'ь', 'ъ', 'й',
                ])
            {
                format!("{candidate}е")
            } else {
                continue;
            };
            if projected != t.raw && near(&lower, &projected) {
                return false;
            }
        }
    }
    // A venue followed by a locative is weaker than a travel verb:
    // use it only with the exact attested stem, never for an
    // unattested oblique that may have an extra error in the stem.
    let soft_stem = t.raw.strip_suffix('е').is_some_and(|stem| {
        choices
            .iter()
            .any(|s| s.strip_suffix('ь') == Some(stem) && name_case(s, true))
    });
    if governed.is_some_and(|position| {
        // The location form of a borrowed place may be missing from the
        // graph even though the exact nominative is a spelling candidate.
        // Check that the ending is licensed by the local preposition.
        let base = |stem: &str, suffix: &str| {
            choices
                .iter()
                .any(|s| s.strip_suffix(suffix) == Some(stem) && name_case(s, true))
        };
        match position {
            "в" | "на" => {
                t.raw.strip_suffix('е').is_some_and(|stem| {
                    base(stem, "а")
                        || base(stem, "ь")
                        || base(stem, "")
                            && !stem.ends_with(['а', 'е', 'и', 'о', 'у', 'ы', 'э', 'ю', 'я', 'ё'])
                }) || endpoint && t.raw.strip_suffix('у').is_some_and(|stem| base(stem, "а"))
            }
            "из" | "до" => t
                .raw
                .strip_suffix(['ы', 'и'])
                .is_some_and(|stem| base(stem, "а")),
            _ => false,
        }
    }) && (!lower.windows(2).any(|w| w[0] == w[1]) || soft_stem)
        && choices.iter().all(|s| {
            let other = s.to_lowercase();
            !near(&lower, s)
                || s.contains(' ')
                || other.len() <= t.lower.len()
                    && (other.len() != t.lower.len()
                        || other.chars().zip(&lower).filter(|(a, b)| a != *b).count() == 1)
        })
    {
        return true;
    }
    if local && !(left || located || list || endpoint) {
        return false;
    }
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

fn locative_preposition(t: &Token) -> bool {
    matches!(t.raw, "in" | "to" | "near" | "from" | "outside") && (t.has("IN") || t.has("TO"))
}
