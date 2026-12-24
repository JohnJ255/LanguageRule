//! Exceptions to isolated-word spelling, evaluated per occurrence. These
//! predicates must not change readings or whitelist a token in other contexts.
use crate::{Language, Lexicon, Speller, Token};
use regex::Regex;
use std::sync::LazyLock;

pub(super) fn titled(word: &str, cyrillic: bool) -> bool {
    let mut letters = word.chars();
    let Some(first) = letters.next() else {
        return false;
    };
    if cyrillic {
        matches!(first, 'А'..='Я' | 'Ё') && letters.all(|c| matches!(c, 'а'..='я' | 'ё'))
    } else {
        first.is_ascii_uppercase() && letters.all(|c| c.is_ascii_lowercase())
    }
}

// A Latin name can contain accents on either side of the boundary.
// Do not fold letters or allow a second script even for a single glyph.
pub(super) fn name_case(word: &str, ru: bool) -> bool {
    if ru || word.is_ascii() {
        return titled(word, ru);
    }
    static LATIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{Latin}+$").unwrap());
    word.starts_with(char::is_uppercase)
        && word.chars().skip(1).all(char::is_lowercase)
        && LATIN.is_match(word)
}

pub(super) fn name_anchor(token: &Token, ru: bool) -> bool {
    if !name_case(token.raw, ru) || token.raw.chars().count() < 3 {
        return false;
    }
    if ru {
        return token.readings.iter().any(|r| {
            r.pos.starts_with("NN:Name:")
                || r.pos.starts_with("NN:Patr:")
                || r.pos.starts_with("NN:Fam:")
        });
    }
    // Don't take determiners, pronouns or adjective readings for given
    // names simply because the token is sentence-initial.
    token.has("NNP") && token.readings.iter().all(|r| r.pos.starts_with("NN"))
}

pub(super) fn acronym(s: &str) -> bool {
    (2..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_uppercase())
}

// Verify the definition of an initialism, in either order. A long
// form has one attested title-case word per letter, optionally separated
// by a single connector. Never search beyond this bounded phrase.
pub(super) fn expanded_acronym(text: &str, tokens: &[Token], i: usize) -> bool {
    let t = &tokens[i];
    let Some(next) = tokens.get(i + 1) else {
        return false;
    };
    let n = t.raw.len();
    let matches = |words: &[Token]| {
        let mut letters = t.raw.bytes();
        let mut connector = true;
        for (j, w) in words.iter().enumerate() {
            if j > 0 && (w.first || &text[words[j - 1].end..w.start] != " ") {
                return false;
            }
            if !connector && matches!(w.raw, "of" | "for" | "in" | "on" | "and" | "the") {
                connector = true;
                continue;
            }
            if w.raw.len() < 2
                || !titled(w.raw, false)
                || w.original_readings().is_empty()
                || letters.next() != w.raw.bytes().next()
            {
                return false;
            }
            connector = false;
        }
        !connector && letters.next().is_none()
    };
    match next.raw {
        ")" if i >= 2 && t.end == next.start && &text[tokens[i - 2].end..t.start] == " (" => {
            let before = &tokens[..i - 1];
            (n..2 * n).any(|len| {
                let Some(start) = before.len().checked_sub(len) else {
                    return false;
                };
                // A longer uninterrupted title cannot define an abbreviation
                // of just its suffix. A leading article is not part of the name.
                if start > 0 {
                    let prev = &before[start - 1];
                    if titled(prev.raw, false)
                        && !matches!(prev.raw, "The" | "A" | "An")
                        && &text[prev.end..before[start].start] == " "
                    {
                        return false;
                    }
                }
                matches(&before[start..])
            })
        }
        "(" if &text[t.end..next.start] == " " => {
            let tail = &tokens[i + 2..];
            let Some(close) = tail.iter().take(2 * n).position(|w| w.raw == ")") else {
                return false;
            };
            close >= n
                && next.end == tail[0].start
                && tail[close - 1].end == tail[close].start
                && matches(&tail[..close])
        }
        _ => false,
    }
}

fn latin_label(s: &str) -> bool {
    // Either an acronym or a brand with at least two distinct stems.
    if acronym(s) {
        return true;
    }
    let Some((split, _)) = s
        .char_indices()
        .skip(1)
        .find(|(_, c)| c.is_ascii_uppercase())
    else {
        return false;
    };
    split >= 3 && s.len() - split >= 3 && titled(&s[..split], false) && titled(&s[split..], false)
}

pub(super) fn noun_in(t: &Token, lemmas: &[&str]) -> bool {
    t.readings
        .iter()
        .any(|r| r.pos.starts_with("NN") && lemmas.contains(&r.lemma.as_str()))
}

// A short sequence of capitals or a trade name is not sufficient evidence
// in ordinary prose. Look for a noun that actually introduces a label.
pub(super) fn technical(t: &Token, ru: bool) -> bool {
    let labels: &[&str] = if ru {
        &[
            "библиотека",
            "драйвер",
            "кодек",
            "модуль",
            "пакет",
            "приложение",
            "программа",
            "протокол",
            "редактор",
            "сервис",
            "устройство",
            "формат",
        ]
    } else {
        &[
            "codec",
            "device",
            "driver",
            "editor",
            "format",
            "framework",
            "library",
            "module",
            "package",
            "plugin",
            "protocol",
            "software",
            "toolkit",
        ]
    };
    noun_in(t, labels)
}

// The preceding two tokens can express one title ("Dr.") or a relation
// ("village of"). Neither may continue across a sentence or a line break.
pub(super) fn title_before(prev: &Token, earlier: Option<&Token>, ru: bool) -> bool {
    if ru
        && noun_in(
            prev,
            &[
                "академик",
                "доктор",
                "господин",
                "госпожа",
                "сударь",
                "сударыня",
                "профессор",
                "граф",
                "графиня",
                "барон",
                "баронесса",
                "герцог",
                "герцогиня",
                "маркиз",
                "князь",
                "княгиня",
                "лорд",
                "капитан",
                "адмирал",
                "генерал",
                "майор",
                "сэр",
            ],
        )
    {
        return true;
    }
    if !ru
        && matches!(
            prev.raw,
            "Professor"
                | "Mr"
                | "Mrs"
                | "Ms"
                | "Dr"
                | "Prof"
                | "Doctor"
                | "Sir"
                | "Lady"
                | "Lord"
                | "Baron"
                | "Baroness"
                | "Duke"
                | "Duchess"
                | "Count"
                | "Countess"
                | "Prince"
                | "Princess"
                | "King"
                | "Queen"
                | "Emperor"
                | "Empress"
                | "Pharaoh"
                | "Sultan"
                | "President"
                | "Captain"
                | "Admiral"
                | "General"
                | "Major"
        )
    {
        return true;
    }
    if prev.raw != "." {
        return false;
    }
    earlier.is_some_and(|title| {
        if ru {
            matches!(title.lower.as_str(), "акад" | "проф" | "тов")
        } else {
            matches!(title.raw, "Dr" | "Mr" | "Mrs" | "Ms" | "Prof" | "Rev")
        }
    })
}

pub(super) fn place_before(prev: &Token, earlier: Option<&Token>, ru: bool) -> bool {
    if ru {
        return noun_in(
            prev,
            &[
                "город",
                "деревня",
                "озеро",
                "остров",
                "гора",
                "перевал",
                "залив",
                "мыс",
                "водопад",
                "вулкан",
                "хребет",
                "посёлок",
                "поселок",
                "река",
                "село",
                "станция",
                "улица",
            ],
        ) || prev.raw == "." && earlier.is_some_and(|t| t.raw == "г");
    }
    matches!(
        prev.raw,
        "Cape" | "Fort" | "Lake" | "Mount" | "Port" | "River" | "Mountains" | "Gulf" | "Bay"
    ) || prev.raw == "of"
        && earlier
            .is_some_and(|t| noun_in(t, &["city", "island", "town", "village", "gulf", "bay"]))
}

pub(super) fn place_after(next: &Token) -> bool {
    matches!(
        next.raw,
        "Bay"
            | "Creek"
            | "County"
            | "Island"
            | "Lake"
            | "River"
            | "Valley"
            | "Pass"
            | "Falls"
            | "Peak"
            | "Mountains"
    )
}

// A cluster of competing proper names with different initials and the
// same long ending is poor evidence for rewriting a surname. Require both
// an independent left anchor and lexical corroboration of every variant.
// A single close name or a typo in the stem or ending still gets flagged.
fn competing_names(lex: &Lexicon, word: &str, options: &[String]) -> bool {
    if !(2..=4).contains(&options.len()) || word.chars().count() < 7 {
        return false;
    }
    let suffix = word.chars().skip(2).collect::<String>();
    options.iter().all(|candidate| {
        if candidate.chars().next() == word.chars().next() || !candidate.ends_with(&suffix) {
            return false;
        }
        let readings = lex.analyze(candidate);
        !readings.is_empty()
            && readings.iter().all(|r| {
                if lex.lang == Language::Russian {
                    r.pos.starts_with("NN:Fam:")
                } else {
                    r.pos == "NNP"
                }
            })
    })
}

pub(super) fn name(
    text: &str,
    tokens: &[Token],
    i: usize,
    lex: &Lexicon,
    options: &[String],
) -> bool {
    let t = &tokens[i];
    if !t.raw.starts_with(char::is_uppercase) || !t.original_readings().is_empty() {
        return false;
    }
    let ru = lex.lang == Language::Russian;
    let prev = i
        .checked_sub(1)
        .map(|j| &tokens[j])
        .filter(|p| !t.first && &text[p.end..t.start] == " ");
    let next = tokens
        .get(i + 1)
        .filter(|n| !t.last && &text[t.end..n.start] == " ");
    let mut adjacent = prev.into_iter().chain(next);
    let len = t.raw.chars().count();
    let split_only = options.iter().all(|s| s.contains(' '));
    if split_only
        && (3..=40).contains(&len)
        && (latin_label(t.raw)
            || ru && len <= 6 && t.raw.chars().all(|c| matches!(c, 'А'..='Я' | 'Ё')))
        && adjacent.clone().any(|n| technical(n, ru))
    {
        return true;
    }
    if ru && t.raw.bytes().all(|b| b.is_ascii_alphabetic()) {
        // A local switch of alphabet is evidence only inside Russian
        // prose. A lone title-cased word or a mixed-script typo is not.
        if !options.is_empty()
            || !(latin_label(t.raw)
                || (t.raw.len() >= 3
                    && titled(t.raw, false)
                    && adjacent
                        .any(|n| acronym(n.raw) || (n.raw.len() >= 3 && titled(n.raw, false)))))
        {
            return false;
        }
        return tokens[..i]
            .iter()
            .rev()
            .take(4)
            .take_while(|p| !p.last)
            .chain(tokens[i + 1..].iter().take(4).take_while(|n| !n.first))
            .any(|word| {
                !word.readings.is_empty()
                    && word.lower.starts_with(|c| matches!(c, 'а'..='я' | 'ё'))
            });
    }
    if !(4..=40).contains(&len) || !name_case(t.raw, ru) {
        return false;
    }
    let earlier = prev.and_then(|p| {
        let q = tokens.get(i.checked_sub(2)?)?;
        let gap = if p.raw == "." { "" } else { " " };
        (!p.first && &text[q.end..p.start] == gap).then_some(q)
    });
    if (options.is_empty() || len >= 7 && split_only)
        && (prev.is_some_and(|p| place_before(p, earlier, ru))
            || !ru && next.is_some_and(place_after))
    {
        return true;
    }
    if options.is_empty() && next.is_some_and(|n| name_anchor(n, ru)) {
        return true;
    }
    prev.is_some_and(|p| name_anchor(p, ru) || title_before(p, earlier, ru))
        && (options.is_empty() || competing_names(lex, t.raw, options))
}

// A possessive suffix hides both the name boundary and nearby dictionary
// spellings. Only inspect the stem in an anchored nominal phrase.
pub(super) fn possessive_stem<'a>(text: &str, ts: &[Token<'a>], i: usize) -> Option<&'a str> {
    let t = &ts[i];
    let stem = t
        .raw
        .strip_suffix("'s")
        .or_else(|| t.raw.strip_suffix("’s"))?;
    let prev = ts.get(i.checked_sub(1)?)?;
    let next = ts.get(i + 1)?;
    if t.first
        || t.last
        || !(4..=40).contains(&stem.chars().count())
        || !name_case(stem, false)
        || !next.has("NN")
        || next.has("NNP")
        || &text[prev.end..t.start] != " "
        || &text[t.end..next.start] != " "
    {
        return None;
    }
    let earlier = i
        .checked_sub(2)
        .and_then(|p| ts.get(p))
        .filter(|p| p.end == prev.start);
    (name_anchor(prev, false) || title_before(prev, earlier, false)).then_some(stem)
}

// Known, capitalized parts: two proper names (routes or double names)
// or a productive prefix attached to a proper name. Never infer a name
// from title case alone, or treat two title-cased common nouns as one.
pub(super) fn named_compound(lex: &Lexicon, speller: &Speller, word: &str) -> bool {
    let base = word.strip_suffix("'s").unwrap_or(word);
    let Some((first, last)) = base.split_once('-') else {
        return false;
    };
    let proper = |s: &str| {
        (3..=40).contains(&s.len())
            && name_case(s, false)
            && speller.accepts(s)
            && lex.analyze(s).iter().any(|r| r.pos == "NNP")
    };
    if first.eq_ignore_ascii_case(last) || !proper(last) {
        return false;
    }
    if proper(first) {
        return true;
    }
    base == word
        && (first.bytes().all(|c| c.is_ascii_lowercase()) || titled(first, false))
        && matches!(
            first.to_ascii_lowercase().as_str(),
            "anti" | "pre" | "post" | "pro" | "non" | "neo" | "pan" | "trans"
        )
}

// English noun + participle as a single premodifier. A hyphen and two
// dictionary hits alone do not license a compound. Keep a spelling alert
// for unknown components, decomposed adverbs and missing nominal heads.
// Another hyphenated dictionary entry may be an unrelated participle;
// preserve spelling suggestions for solid and open compounds instead.
pub(super) fn modifier(lex: &Lexicon, speller: &Speller, word: &str, head: &Token) -> bool {
    let Some((noun, participle)) = word.split_once('-') else {
        return false;
    };
    if !head.has("NN")
        || head.has("NNP")
        || noun.len() < 3
        || participle.len() < 3
        || !participle.bytes().all(|b| b.is_ascii_lowercase())
        || !(noun.bytes().all(|b| b.is_ascii_lowercase()) || titled(noun, false))
        || !speller.accepts(noun)
        || !speller.accepts(participle)
        || speller.forbidden(word)
    {
        return false;
    }
    let base = lex.analyze(&noun.to_ascii_lowercase());
    if noun.ends_with("ly") && base.iter().any(|r| r.pos == "RB") {
        return false;
    }
    let common = base
        .iter()
        .any(|r| matches!(r.pos.as_str(), "NN" | "NN:U" | "NN:UN"));
    // The right side is not always a participle. Require a specific
    // relational adjective or a cardinal followed by a singular unit,
    // not any combination of attested words ("three-days" stays visible).
    let tail = lex.analyze(participle);
    let left = noun.to_ascii_lowercase();
    // A later, broader noun + participle fallback must not re-admit
    // a rejected prefix through its homonymous noun reading.
    if super::derived::prefix_conflict(lex, &left, &tail) {
        return false;
    }
    if super::derived::licensed(lex, &left, participle, &base, &tail, None, Some(head)) {
        return true;
    }
    // A multiplier must introduce a frequency, not a duration or
    // arbitrary adverb. Both readings are independently attested.
    if matches!(left.as_str(), "once" | "twice" | "thrice")
        && base.iter().any(|r| r.pos == "RB")
        && matches!(
            participle,
            "daily" | "weekly" | "monthly" | "quarterly" | "yearly"
        )
        && tail.iter().any(|r| r.pos == "JJ")
    {
        return true;
    }
    // Size or degree + noun used attributively. Keep this directional:
    // spelling both halves correctly is not sufficient evidence.
    if base.iter().any(|r| r.pos == "JJ")
        && tail
            .iter()
            .any(|r| matches!(r.pos.as_str(), "NN" | "NN:U" | "NN:UN"))
        && matches!(
            (left.as_str(), participle),
            ("large" | "small", "print" | "scale" | "format")
                | ("full", "size" | "scale" | "length" | "color")
                | ("short" | "long", "term" | "range" | "distance")
                | (
                    "high" | "low",
                    "pressure"
                        | "speed"
                        | "cost"
                        | "quality"
                        | "risk"
                        | "density"
                        | "contrast"
                        | "resolution"
                        | "frequency"
                        | "intensity"
                        | "volume"
                        | "voltage"
                        | "energy"
                        | "temperature"
                        | "impact"
                )
        )
    {
        return true;
    }
    if common
        && participle == "wide"
        && tail.iter().any(|r| r.pos == "JJ")
        && matches!(
            left.as_str(),
            "city"
                | "county"
                | "state"
                | "country"
                | "campus"
                | "school"
                | "district"
                | "company"
                | "industry"
                | "community"
                | "organization"
                | "system"
                | "network"
        )
    {
        return true;
    }
    if common
        && matches!(
            participle,
            "free" | "proof" | "resistant" | "friendly" | "ready" | "specific"
        )
        && tail.iter().any(|r| r.pos == "JJ")
    {
        return true;
    }
    if base.iter().any(|r| r.pos == "CD")
        && matches!(
            participle,
            "second"
                | "minute"
                | "hour"
                | "day"
                | "week"
                | "month"
                | "year"
                | "inch"
                | "foot"
                | "mile"
                | "meter"
                | "kilometer"
                | "pound"
                | "liter"
                | "page"
                | "seat"
                | "room"
                | "layer"
                | "level"
                | "stage"
                | "step"
                | "part"
                | "section"
                | "tier"
        )
        && tail
            .iter()
            .any(|r| matches!(r.pos.as_str(), "NN" | "NN:UN"))
    {
        return true;
    }
    // A capitalized place can introduce a passive modifier ("Texas-trained
    // surgeon"). Lowercasing alone loses NNP; don't grant it to any capital.
    let proper = !common && titled(noun, false) && lex.analyze(noun).iter().any(|r| r.pos == "NNP");
    if proper
        && participle == "language"
        && lex.analyze(noun).iter().any(|r| r.pos == "JJ")
        && tail.iter().any(|r| r.pos.starts_with("NN"))
    {
        return true;
    }
    (common || proper)
        && tail
            .iter()
            .any(|r| r.pos == "VBN" || common && r.pos == "VBG")
}
