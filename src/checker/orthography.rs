//! Exceptions to isolated-word spelling, evaluated per occurrence. These
//! predicates must not change readings or whitelist a token in other contexts.
use crate::{Language, Lexicon, Speller, Token};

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

pub(super) fn name_anchor(token: &Token, ru: bool) -> bool {
    if !titled(token.raw, ru) || token.raw.chars().count() < 3 {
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

fn acronym(s: &str) -> bool {
    (2..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_uppercase())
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
    if !(4..=40).contains(&len) || !titled(t.raw, ru) {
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
    {
        return false;
    }
    let base = lex.analyze(&noun.to_ascii_lowercase());
    base.iter()
        .any(|r| matches!(r.pos.as_str(), "NN" | "NN:U" | "NN:UN"))
        && !(noun.ends_with("ly") && base.iter().any(|r| r.pos == "RB"))
        && lex
            .analyze(participle)
            .iter()
            .any(|r| matches!(r.pos.as_str(), "VBN" | "VBG"))
}
