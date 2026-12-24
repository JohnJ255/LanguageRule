//! Productive compounds. Spelling alone is not proof that a compound
//! has one lemma, nor that an apposition makes sense.
use crate::{Lexicon, Reading, Speller, Token};
use std::collections::BTreeSet;

mod pairs;
pub(crate) mod productive;
pub(crate) use pairs::rank_particle;

// In two-part names with a fixed first element only the noun declines.
// Require the *whole* dual-capital nominative in the spelling dictionary:
// an arbitrary prefix and a valid place name do not license a compound.
pub(crate) fn proper_compound(lex: &Lexicon, speller: &Speller, raw: &str) -> Option<String> {
    use crate::morphology::title;
    let separator = raw.chars().find(|c| matches!(c, '-' | '‐' | '‑'))?;
    let (first, last) = raw.split_once(separator)?;
    if !last.chars().all(char::is_alphabetic) {
        return None;
    }
    let (prefix, noun) = (first.to_lowercase(), last.to_lowercase());
    let (left, right) = (title(&prefix), title(&noun));
    let shouting = raw == raw.to_uppercase();
    if !shouting && (first != prefix && first != left || last != noun && last != right)
        || !lex.analyze(&prefix).iter().any(|r| r.pos == "ADJ:Posit")
        || !lex.analyze(&noun).iter().any(|r| {
            r.pos.starts_with("NN:Inanim:")
                && r.pos.contains(":Sin:")
                && speller.accepts(&format!("{left}-{}", title(&r.lemma)))
        })
    {
        return None;
    }
    Some(if shouting {
        raw.to_owned()
    } else {
        format!("{left}{separator}{right}")
    })
}

fn colour(lemma: &str) -> bool {
    matches!(
        lemma,
        "красный"
            | "жёлтый"
            | "зелёный"
            | "синий"
            | "белый"
            | "чёрный"
            | "серый"
            | "голубой"
            | "золотой"
            | "серебряный"
            | "коричневый"
            | "карий"
            | "рыжий"
            | "розовый"
            | "лиловый"
            | "алый"
            | "оранжевый"
            | "фиолетовый"
            | "багровый"
            | "бордовый"
            | "вишнёвый"
            | "бурый"
            | "бирюзовый"
            | "малиновый"
            | "бежевый"
            | "пурпурный"
            | "лазурный"
            | "изумрудный"
            | "янтарный"
            | "стальной"
            | "сиреневый"
            | "медный"
            | "зеленоватый"
            | "серебристый"
    )
}

fn colour_modifier(lex: &Lexicon, part: &str) -> bool {
    if matches!(
        part,
        "светло"
            | "тёмно"
            | "темно"
            | "ярко"
            | "бледно"
            | "нежно"
            | "грязно"
            | "густо"
            | "матово"
            | "тускло"
            | "насыщенно"
            | "пронзительно"
            | "иссиня"
            | "изжелта"
    ) {
        return true;
    }
    linked_colour(lex, part)
}

fn linked_colour(lex: &Lexicon, part: &str) -> bool {
    // Linking vowels are not free-standing dictionary words. Try full
    // adjectives as well as short neuters; never infer from -о alone.
    if !part.ends_with(['о', 'е']) {
        return false;
    }
    let stem = &part[..part.len() - 2];
    let endings: &[&str] = if part.ends_with('е') {
        &["ий"]
    } else {
        &["ый", "ий", "ой"]
    };
    endings.iter().any(|end| colour(&format!("{stem}{end}")))
        || lex
            .analyze(part)
            .iter()
            .any(|r| r.pos == "ADJ:Short:Neut" && colour(&r.lemma))
}

fn shade(lex: &Lexicon, word: &str) -> bool {
    lex.analyze(word)
        .iter()
        .any(|r| r.pos.starts_with("ADJ:Posit:") && colour(&r.lemma))
}

// A stand-alone short adjective can also be a predicate. For productive
// colour pairs, unlike the usual shade modifiers, require evidence of an
// agreeing head noun. Do not mix number and case from separate readings.
pub(crate) fn shade_pair(lex: &Lexicon, prefix: &str, word: &Token, head: Option<&Token>) -> bool {
    if !prefix.ends_with(['о', 'е']) || !word.has("ADJ:Posit:") {
        return false;
    }
    if matches!(
        prefix,
        "светло" | "тёмно" | "темно" | "бледно" | "грязно" | "иссиня" | "ярко"
    ) {
        return shade(lex, &word.lower);
    }
    let Some(head) = head.filter(|n| n.space && !n.first && n.has("NN:")) else {
        return false;
    };
    word.readings.iter().any(|a| {
        let Some((feature, case)) = a
            .pos
            .strip_prefix("ADJ:Posit:")
            .and_then(|s| s.split_once(':'))
        else {
            return false;
        };
        colour(&a.lemma)
            && head.readings.iter().any(|n| {
                if !common(&n.pos) {
                    return false;
                }
                let mut parts = n.pos.rsplit(':');
                parts.next() == Some(case)
                    && match parts.next() {
                        Some("PL") => feature == "PL",
                        Some("Sin") => parts.next() == Some(feature),
                        _ => false,
                    }
            })
    }) && linked_colour(lex, prefix)
}

pub(crate) fn half(lex: &Lexicon, word: &str) -> bool {
    word.starts_with(['а', 'е', 'ё', 'и', 'о', 'у', 'ы', 'э', 'ю', 'я', 'л'])
        && lex
            .analyze(word)
            .iter()
            .any(|r| common(&r.pos) && r.pos.ends_with(":Sin:R"))
}

// Use the same test for accepting the compound and proposing it. A
// genitive alone is unsafe: пол can mean a floor or a person's sex.
// Keep vowel- and л-initial units in the hyphenated class above.
pub(crate) fn half_measure(lex: &Lexicon, word: &str) -> bool {
    lex.analyze(word).iter().any(|r| {
        r.pos.starts_with("NN:Inanim:")
            && r.pos.ends_with(":Sin:R")
            && matches!(
                r.lemma.as_str(),
                "путь"
                    | "дорога"
                    | "метр"
                    | "километр"
                    | "сантиметр"
                    | "миллиметр"
                    | "миля"
                    | "верста"
                    | "шаг"
                    | "круг"
                    | "стакан"
                    | "бутылка"
                    | "чашка"
                    | "бокал"
                    | "ведро"
                    | "килограмм"
                    | "тонна"
                    | "грамм"
                    | "дюжина"
                    | "страница"
                    | "строка"
                    | "книга"
                    | "тетрадь"
            )
    })
}

fn common(pos: &str) -> bool {
    pos.starts_with("NN:Anim:") || pos.starts_with("NN:Inanim:")
}

fn compatible(left: &str, right: &str) -> bool {
    // Number and case must come from the SAME reading on each side.
    let shared = |keys: &[&str]| {
        keys.iter()
            .any(|key| left.split(':').any(|x| x == *key) && right.split(':').any(|x| x == *key))
    };
    common(left)
        && common(right)
        && shared(&["Sin", "PL"])
        && shared(&["Nom", "R", "D", "V", "T", "P", "2R", "2P"])
}

// The dictionary distinguishes gendered numerals (одна, две) from
// those without gender (три). Accusative alone is ambiguous for animacy:
// both два and трёх can be V, but they cannot form a range together.
fn approximate(a: &Reading, b: &Reading) -> bool {
    let number = |r: &Reading| {
        r.pos.starts_with("NumC:")
            || r.pos.starts_with("Num:") && matches!(r.lemma.as_str(), "один" | "два" | "полтора")
    };
    let Some((left, case)) = a.pos.rsplit_once(':') else {
        return false;
    };
    let Some((right, other)) = b.pos.rsplit_once(':') else {
        return false;
    };
    if case != other {
        return false;
    }
    if number(a) && number(b) {
        return case != "V" && (left == "NumC" || right == "NumC" || left == right);
    }
    let Some(gender) = left
        .strip_prefix("NN:Inanim:")
        .and_then(|s| s.strip_suffix(":Sin"))
    else {
        return false;
    };
    matches!(
        a.lemma.as_str(),
        "секунда" | "минута" | "час" | "день" | "неделя" | "месяц" | "год"
    ) && (b.lemma == "другой" && right.strip_prefix("ADJ:MPR:") == Some(gender)
        || b.lemma == "два" && right.strip_prefix("Num:") == Some(gender) && case == "Nom")
}

// Keep the left component fixed only for musical roles and listed
// compound lemmas. Do not freeze the left noun in declining appositions.
pub(crate) fn listed_inflection(lex: &Lexicon, speller: &Speller, word: &str) -> bool {
    let Some((prefix, head)) = word.split_once('-') else {
        return false;
    };
    let fixed = pairs::modifier(prefix)
        || matches!(
            prefix,
            "колл"
                | "дресс"
                | "альфа"
                | "бета"
                | "гамма"
                | "стриптиз"
                | "хот"
                | "бизнес"
                | "пресс"
                | "фитнес"
                | "арт"
                | "стрип"
                | "тайм"
                | "брейк"
                | "прокси"
                | "секс"
        );
    if head.contains('-') || !fixed && !prefix.ends_with('о') || !speller.accepts(head) {
        return false;
    }
    lex.analyze(head).iter().any(|r| {
        if common(&r.pos) && pairs::fixed_modifier(prefix, &r.lemma) {
            return true;
        }
        (if fixed {
            common(&r.pos)
        } else {
            r.pos.starts_with("ADJ:Posit:")
        }) && head != r.lemma
            && speller.accepts(&format!("{prefix}-{}", r.lemma))
    })
}

fn agrees(left: &[Reading], pos: &str) -> bool {
    left.iter().any(|a| compatible(&a.pos, pos))
}

// In emphatic repetition the second occurrence retains the complete
// inflection, including any explicit dots. A pair of half-actions has two
// different adverbial bases, not an arbitrary string after each prefix.
fn paired_expression(lex: &Lexicon, prefix: &str, tail: &str) -> bool {
    if tail.strip_prefix("пре") == Some(prefix) {
        return lex.analyze(prefix).iter().any(|r| {
            r.pos.starts_with("ADJ:Posit:") || r.pos == "ADV" && prefix.ends_with(['о', 'е'])
        });
    }
    if let (Some(a), Some(b)) = (prefix.strip_prefix("полу"), tail.strip_prefix("полу")) {
        return a != b
            && [a, b].into_iter().all(|part| {
                part.chars().count() >= 3
                    && lex.analyze(part).iter().any(|r| {
                        r.pos == "ADV"
                            || r.pos.starts_with("DPT:Real:") && r.pos.ends_with(":IMPFV")
                    })
            });
    }
    if matches!(tail, "таки" | "то") {
        return lex.analyze(prefix).iter().any(|r| {
            let pos = r.pos.as_str();
            pos.starts_with("VB:Past:")
                || pos.starts_with("VB:Fut:")
                || pos.starts_with("VB:Real:")
                || pos.starts_with("VB:IMP:")
                || tail == "то" && common(pos)
        });
    }
    false
}

pub(crate) fn accepts(lex: &Lexicon, word: &str) -> bool {
    let Some((prefix, tail)) = word.rsplit_once('-') else {
        return false;
    };
    let parts: Vec<_> = prefix.split('-').collect();
    if parts.len() <= 3 && parts.iter().all(|p| colour_modifier(lex, p)) && shade(lex, tail) {
        return true;
    }
    if prefix == "пол" {
        return half(lex, tail);
    }
    if !productive::readings(lex, word).is_empty() {
        return true;
    }
    if parts.len() != 1 || prefix == "полу" {
        return false;
    }
    if paired_expression(lex, prefix, tail) {
        return true;
    }
    let right = lex.analyze(tail);
    if matches!(prefix, "онлайн" | "зомби") {
        return right.iter().any(|r| common(&r.pos));
    }
    if prefix == tail {
        return right.iter().any(|r| {
            common(&r.pos)
                || matches!(
                    r.pos.split(':').next(),
                    Some("ADV" | "ADJ" | "VB" | "PNN" | "NumC" | "INTERJECTION" | "PARTICLE")
                )
        });
    }
    // A music genre used as a fixed modifier also has a noun
    // homograph. Coinciding nominatives alone cannot license a new
    // genre compound; listed_inflection checks the lexical evidence.
    if pairs::genre(prefix) && right.iter().any(|r| r.pos.starts_with("NN:Inanim:")) {
        return right
            .iter()
            .any(|r| common(&r.pos) && pairs::fixed_modifier(prefix, &r.lemma));
    }
    let left = lex.analyze(prefix);
    right.iter().any(|r| {
        agrees(&left, &r.pos)
            || left
                .iter()
                .any(|a| approximate(a, r) || pairs::parallel(a, r))
    })
}

pub(crate) fn corrections(lex: &Lexicon, speller: &Speller, word: &str) -> Vec<String> {
    let Some((prefix, tail)) = word.rsplit_once('-') else {
        return vec![];
    };
    let lower = prefix.to_lowercase();
    if tail == "же" && !lex.analyze(&lower).is_empty()
        || lower == "как" && matches!(tail, "раз" | "будто" | "бы")
        || matches!(lower.as_str(), "всё" | "все") && matches!(tail, "равно" | "ещё" | "еще")
    {
        return vec![format!("{prefix} {tail}")];
    }
    // Keep spelling rank before lexicographic order. A misspelled noun
    // may need inflection as well as an edit to its stem.
    let mut candidates = BTreeSet::new();
    let left = lex.analyze(&lower);
    let nominal = left.iter().any(|r| common(&r.pos))
        && !matches!(lower.as_str(), "пол" | "полу")
        && !pairs::modifier(&lower);
    let mut seen = BTreeSet::new();
    let corrections = speller.replacements(tail);
    for (rank, corrected) in std::iter::once(tail)
        .chain(corrections.iter().map(String::as_str))
        .enumerate()
    {
        if rank > 0 {
            let fixed = format!("{lower}-{}", corrected.to_lowercase());
            if !speller.forbidden(&fixed)
                && (accepts(lex, &fixed)
                    || pairs::modifier(&lower) && listed_inflection(lex, speller, &fixed))
            {
                candidates.insert((rank, 0, format!("{prefix}-{corrected}")));
            }
        }
        if nominal {
            for r in lex.analyze(corrected).iter().filter(|r| common(&r.pos)) {
                if !seen.insert(r.lemma.clone()) {
                    continue;
                }
                for form in lex.generate(&r.lemma, |tag| agrees(&left, tag)) {
                    if speller.accepts(&form) {
                        candidates.insert((rank, 1, format!("{prefix}-{form}")));
                    }
                }
            }
        }
    }
    let mut unique = BTreeSet::new();
    candidates
        .into_iter()
        .map(|(_, _, value)| value)
        .filter(|v| v != word && unique.insert(v.clone()))
        .take(10)
        .collect()
}

pub(crate) fn missing_yo(lex: &Lexicon, speller: &Speller, word: &str) -> Option<String> {
    let normalized = word.replace(['‐', '‑'], "-").to_lowercase();
    if !accepts(lex, &normalized) {
        return None;
    }
    let mut offset = 0;
    let mut result = word.to_owned();
    for part in word.split_inclusive(['-', '‐', '‑']) {
        let value = part.trim_end_matches(['-', '‐', '‑']);
        if let Some(s) = speller.missing_yo(value, lex) {
            result.replace_range(offset..offset + value.len(), &s);
        }
        offset += part.len();
    }
    (result != word && accepts(lex, &result.replace(['‐', '‑'], "-").to_lowercase()))
        .then_some(result)
}
