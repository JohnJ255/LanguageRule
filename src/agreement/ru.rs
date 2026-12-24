//! Contexts where an isolated Russian word has several valid readings.
use super::{unique, Lexicon, Token};

// A detached comparison may follow a complete predicate and its
// locative complement. A bare nominal after "как" is not by itself
// proof of an adverbial idiom. Do not look across a clause boundary.
pub(super) fn free_comparison(left: &[Token], right: &[Token]) -> bool {
    let [.., verb, prep, place] = left else {
        return false;
    };
    let [link, image, ..] = right else {
        return false;
    };
    !prep.first
        && !place.first
        && !link.first
        && !image.first
        && link.lower == "как"
        && matches!(
            prep.lower.as_str(),
            "из" | "с" | "в" | "на" | "над" | "под" | "по" | "за" | "через" | "к"
        )
        && place.has("NN:")
        && image.has("NN:")
        && (verb.has("VB:Past:") || verb.has("VB:Real:") || verb.has("VB:Fut:"))
}

pub(super) fn paired_names(a: &Token, b: &Token, verb: &Token, lex: &Lexicon) -> Option<String> {
    // "Сестра и помощница" can refer to a single person. Only offer
    // a plural for two distinct, recognisable nominative given names.
    let name = |t: &Token| {
        t.raw.starts_with(char::is_uppercase)
            && t.readings
                .iter()
                .any(|r| r.pos.starts_with("NN:Name:") && r.pos.ends_with(":Sin:Nom"))
    };
    if a.lower == b.lower || !name(a) || !name(b) || !verb.raw.starts_with(char::is_lowercase) {
        return None;
    }
    past_plural(verb, lex)
}

pub(super) fn past_plural(verb: &Token, lex: &Lexicon) -> Option<String> {
    unique(
        verb.readings
            .iter()
            .filter(|r| r.pos.starts_with("VB:Past:"))
            .filter_map(|r| {
                r.pos
                    .rsplit_once(':')
                    .map(|(base, _)| (&r.lemma, format!("{base}:PL")))
            })
            .flat_map(|(lemma, tag)| lex.generate(lemma, |p| p == tag)),
    )
}

// Initial locative phrases can license agreement with a subject *after*
// the predicate. Some spatial prepositions double as adverbs, so the
// caller also has to verify the case of their nominal complement.
fn postposed_case(prep: &Token) -> Option<&'static str> {
    match prep.lower.as_str() {
        "на" | "в" | "во" => Some(":P"),
        "до" | "около" | "из" | "из-за" | "у" | "возле" | "от" | "с" | "со" => {
            Some(":R")
        }
        "вдоль" | "вокруг" | "вблизи" | "напротив" | "среди" | "посреди" | "внутри" | "вне"
        | "позади" | "впереди" | "близ" | "мимо"
            if prep.has("PREP") =>
        {
            Some(":R")
        }
        "над" | "под" | "за" | "перед" | "надо" | "подо" | "передо" | "между" => {
            Some(":T")
        }
        "по" => Some(":D"),
        _ => None,
    }
}

// Check number, gender and case against one noun reading. In oblique
// phrases a cardinal takes a plural head; "обеим" and "обоим" also
// constrain the lexical gender even though the head is plural.
fn locative_head(
    r: &super::Reading,
    case: &str,
    numeral: Option<&Token>,
    adj: Option<&Token>,
) -> bool {
    if !r.pos.starts_with("NN:") || !r.pos.ends_with(case) {
        return false;
    }
    let mut fields = r.pos.rsplit(':').skip(1);
    let (Some(number), Some(gender)) = (fields.next(), fields.next()) else {
        return false;
    };
    let feature = if number == "PL" { "PL" } else { gender };
    numeral.is_none_or(|n| {
        number == "PL"
            && n.readings.iter().any(|nr| {
                nr.pos == "NumC:D"
                    || (matches!(nr.lemma.as_str(), "два" | "оба")
                        && nr.pos.ends_with(":D")
                        && nr.pos.split(':').nth(1) == Some(gender))
            })
    }) && adj.is_none_or(|a| {
        a.readings.iter().any(|ar| {
            ar.pos.starts_with("ADJ:")
                && ar.pos.ends_with(case)
                && ar.pos.split(':').nth(2) == Some(feature)
        })
    })
}

// Accept a single genitive dependent, optionally modified. Only relational
// heads can take it; never swallow a free-standing noun as extra context.
fn genitive_dependent(words: &[Token]) -> bool {
    let (adj, head) = match words {
        [noun] => (None, noun),
        [modifier, noun] => (Some(modifier), noun),
        _ => return false,
    };
    head.readings
        .iter()
        .any(|r| locative_head(r, ":R", None, adj))
}

fn locative_group(prep: &Token, words: &[Token], case: &str) -> bool {
    // For personal pronouns case precedes person, unlike the final
    // field of a noun. "Между" needs a plural or coordinated object;
    // coordination is deliberately outside this bounded pattern.
    if let [pronoun] = words {
        if case != ":D"
            && pronoun.readings.iter().any(|r| {
                r.pos.starts_with("PNN:")
                    && (prep.lower != "между" || r.pos.starts_with("PNN:PL:"))
                    && r.pos.rsplit_once(':').is_some_and(|(prefix, person)| {
                        prefix.ends_with(case)
                            && matches!(person, "P1" | "P2" | "P3")
                            && (person != "P3" || pronoun.lower.starts_with('н'))
                    })
            })
        {
            return true;
        }
    }
    let (numeral, words) = match words {
        [n, more @ ..] if case == ":D" && n.has("Num") => (Some(n), more),
        _ => (None, words),
    };
    let (adj, words) = match words {
        [a, more @ ..] if !more.is_empty() && a.has("ADJ:") => (Some(a), more),
        _ => (None, words),
    };
    let Some((head, rest)) = words.split_first() else {
        return false;
    };
    head.readings.iter().any(|r| {
        if !locative_head(r, case, numeral, adj)
            || (prep.lower == "между" && !r.pos.ends_with(":PL:T"))
        {
            return false;
        }
        let relational = matches!(
            r.lemma.as_str(),
            "сторона"
                | "край"
                | "берег"
                | "склон"
                | "обочина"
                | "бок"
                | "центр"
                | "окраина"
                | "угол"
                | "граница"
                | "периметр"
                | "дно"
                | "поверхность"
                | "стена"
                | "крыша"
                | "вершина"
                | "подножие"
                | "конец"
                | "середина"
        );
        // A dative after "по" can equally express time, instruction or
        // attribution ("по словам ..."); limit it to spatial nouns.
        if case == ":D"
            && !relational
            && !matches!(
                r.lemma.as_str(),
                "дорога"
                    | "улица"
                    | "тропа"
                    | "площадь"
                    | "двор"
                    | "поле"
                    | "мост"
                    | "сад"
                    | "лес"
                    | "река"
                    | "вода"
                    | "небо"
                    | "зал"
                    | "комната"
            )
        {
            return false;
        }
        rest.is_empty() || relational && genitive_dependent(rest)
    })
}

pub(super) fn postposed_predicate<'s, 't>(ts: &'s [Token<'t>]) -> Option<&'s [Token<'t>]> {
    // Resolve a compound locative before falling back to a bare
    // preposition. Compare "с крыши" (source) and "рядом с крышей".
    let (prep, phrase, case) = match ts {
        [adverb, prep, rest @ ..] if adverb.has("ADV") && prep.has("PREP") => {
            let case = match (adverb.lower.as_str(), prep.lower.as_str()) {
                ("рядом", "с" | "со") => ":T",
                (
                    "слева"
                    | "справа"
                    | "вдали"
                    | "вдалеке"
                    | "недалеко"
                    | "невдалеке"
                    | "неподалёку"
                    | "неподалеку"
                    | "вблизи",
                    "от",
                ) => ":R",
                _ => return None,
            };
            (prep, rest, case)
        }
        [prep, rest @ ..] => (prep, rest, postposed_case(prep)?),
        [] => return None,
    };
    // At most numeral + adjective + head + adjective + genitive.
    for (index, word) in phrase.iter().take(6).enumerate().skip(1) {
        if word.has("VB:Past:") && locative_group(prep, &phrase[..index], case) {
            return Some(&phrase[index..]);
        }
    }
    None
}

// "Стояло три человека" and "стояли три человека" are both possible.
// Only a masculine/feminine singular verb conflicts with both readings.
// Require a counted animate subject, not a measure or direct object.
pub(super) fn counted_people(verb: &Token, tail: &[Token], lex: &Lexicon) -> Option<String> {
    let [number, rest @ ..] = tail else {
        return None;
    };
    if !number.has("Num") {
        return None;
    }
    let (modifier, noun, after) = match rest {
        [a, n, after @ ..] if a.has("ADJ:Posit:PL:") && n.has("NN:Anim:") => (Some(a), n, after),
        [n, after @ ..] => (None, n, after),
        _ => return None,
    };
    if !after
        .iter()
        .all(|t| matches!(t.raw, "." | "?" | "!" | "…" | "»" | "”"))
        || noun.raw.starts_with(char::is_uppercase)
        || noun.readings.iter().any(|r| !r.pos.starts_with("NN:Anim:"))
        || !verb
            .readings
            .iter()
            .filter(|r| r.pos.starts_with("VB:"))
            .all(|r| {
                // A few activities are tagged transitive even when used
                // absolutely. With animate 2–4, a direct object would
                // need двух/трёх/четырёх; five and up are ambiguous.
                (r.pos.starts_with("VB:Past:INTR:")
                    || r.pos.starts_with("VB:Past:TRANS:")
                        && matches!(
                            r.lemma.as_str(),
                            "ждать" | "ожидать" | "играть" | "петь" | "танцевать"
                        )
                        && matches!(
                            number.lower.as_str(),
                            "два" | "две" | "оба" | "обе" | "три" | "четыре"
                        ))
                    && (r.pos.ends_with(":Masc") || r.pos.ends_with(":Fem"))
            })
    {
        return None;
    }
    let counted = noun.readings.iter().any(|r| {
        let Some(gender) = r.pos.split(':').nth(2) else {
            return false;
        };
        number.readings.iter().any(|n| {
            let small = match n.lemma.as_str() {
                "два" | "оба" if n.pos == format!("Num:{gender}:Nom") => true,
                "три" | "четыре" if n.pos == "NumC:Nom" => true,
                _ if n.pos == "NumC:Nom" => false,
                _ => return false,
            };
            r.pos.ends_with(if small { ":Sin:R" } else { ":PL:R" })
                && modifier.is_none_or(|a| {
                    super::exact(a, "ADJ:Posit:PL:R")
                        || small && gender == "Fem" && super::exact(a, "ADJ:Posit:PL:Nom")
                })
        })
    });
    if !counted {
        return None;
    }
    past_plural(verb, lex)
}

// Even an intransitive predicate can govern an accusative of duration
// or distance ("дежурил долгие часы"). Do not confuse an explicit
// amount with a physical object such as "старые часы".
pub(super) fn adverbial_measure(noun: &Token, modifier: Option<&Token>) -> bool {
    noun.readings.iter().any(|r| {
        r.pos.starts_with("NN:Inanim:")
            && r.pos.ends_with(":V")
            && matches!(
                r.lemma.as_str(),
                "секунда"
                    | "минута"
                    | "час"
                    | "день"
                    | "ночь"
                    | "сутки"
                    | "неделя"
                    | "месяц"
                    | "год"
                    | "век"
                    | "метр"
                    | "километр"
                    | "миля"
                    | "верста"
            )
    }) && modifier.is_none_or(|adj| {
        adj.readings.iter().any(|r| {
            r.pos.starts_with("ADJ:Posit:")
                && r.pos.ends_with(":V")
                && matches!(
                    r.lemma.as_str(),
                    "целый"
                        | "полный"
                        | "долгий"
                        | "длинный"
                        | "многий"
                        | "лишний"
                        | "последний"
                        | "прошлый"
                        | "следующий"
                        | "бессонный"
                )
        })
    })
}

// Place phrases need an actual noun in a case licensed by the preposition.
// In particular, the genitive in "у ворот" is not a second subject.
fn place(tokens: &[Token]) -> bool {
    let [prep, noun, ..] = tokens else {
        return false;
    };
    let case = match prep.lower.as_str() {
        "у" | "возле" | "около" => ":R",
        "в" | "во" | "на" => ":P",
        "за" | "под" | "перед" | "над" => ":T",
        _ => return false,
    };
    prep.has("PREP")
        && noun.readings.iter().any(|r| {
            r.pos.starts_with("NN:")
                && (r.pos.ends_with(case) || case == ":P" && r.pos.ends_with(":2P"))
        })
}

// A plural animate subject can license "не были". Avoid a possible
// genitive of the work ("авторы небыли") and a preposed object.
fn people_subject(prefix: &[Token], subject: &Token) -> bool {
    let prefix = match prefix {
        [dash, rest @ ..] if matches!(dash.raw, "—" | "–" | "«") => rest,
        _ => prefix,
    };
    prefix.len() <= 2
        && prefix
            .iter()
            .all(|a| super::exact(a, "ADJ:Posit:PL:Nom") || super::exact(a, "ADJ:MPR:PL:Nom"))
        && subject
            .readings
            .iter()
            .any(|r| r.pos.starts_with("NN:Anim:") && r.pos.ends_with(":PL:Nom"))
        && subject.readings.iter().all(|r| {
            r.pos.starts_with("VB:IMP:")
                || r.pos.starts_with("NN:Anim:")
                    && r.pos.ends_with(":PL:Nom")
                    && !matches!(
                        r.lemma.as_str(),
                        "автор"
                            | "сочинитель"
                            | "рассказчик"
                            | "писатель"
                            | "читатель"
                            | "слушатель"
                            | "любитель"
                            | "ценитель"
                            | "герой"
                            | "персонаж"
                            | "создатель"
                            | "знаток"
                            | "поклонник"
                            | "критик"
                    )
        })
}

// "Небыли" is also a valid inflection of "небыль". Require a subject
// on the left and a predicate or final location on the right.
pub(super) fn negated_be(left: &[Token], word: &Token, tail: &[Token]) -> bool {
    if word.raw != "небыли" {
        return false;
    }
    let Some((subject, prefix)) = left.split_last() else {
        return false;
    };
    if !matches!(subject.lower.as_str(), "мы" | "вы" | "они") && !people_subject(prefix, subject)
    {
        return false;
    }
    let Some(predicate) = tail.first() else {
        return false;
    };
    if predicate.has("ADJ:Short:PL")
        || predicate
            .readings
            .iter()
            .any(|r| r.pos.starts_with("PT_Short:") && r.pos.ends_with(":PL"))
    {
        return true;
    }
    let len = if matches!(
        predicate.lower.as_str(),
        "там" | "тут" | "здесь" | "дома" | "рядом"
    ) {
        1
    } else if place(tail) {
        2
    } else {
        return false;
    };
    tail.get(len)
        .is_none_or(|t| matches!(t.raw, "." | "?" | "!" | "…" | "»"))
}

// A neuter or masculine direct object can have the same spelling as a
// nominative, even when it belongs to an infinitive after the predicate.
// Recover the gender only for an initial, unambiguous given name. Roles,
// common-gender names, coordinated subjects and fronted objects are unsafe.
pub(super) fn named_past(
    name: &Token,
    verb: &Token,
    tail: &[Token],
    lex: &Lexicon,
) -> Option<String> {
    let complement = tail.first()?;
    if !name.raw.starts_with(char::is_uppercase)
        || !name.has("NN:Name:")
        || !verb.raw.starts_with(char::is_lowercase)
        || !verb.space
        || !complement.space
        || name
            .readings
            .iter()
            .any(|r| r.pos.starts_with("NN:Name:") && r.pos.ends_with(":V"))
    {
        return None;
    }
    let target = unique(name.readings.iter().filter_map(|r| {
        let gender = r.pos.strip_prefix("NN:Name:")?.strip_suffix(":Sin:Nom")?;
        matches!(gender, "Fem" | "Masc").then(|| gender.to_owned())
    }))?;
    if name
        .readings
        .iter()
        .filter_map(super::nominative)
        .any(|g| g != target)
        || !verb.readings.iter().all(|r| {
            r.pos.starts_with("VB:Past:")
                && (r.pos.ends_with(":Fem") || r.pos.ends_with(":Masc"))
                && r.pos.rsplit(':').next() != Some(target.as_str())
        })
    {
        return None;
    }
    let infinitive = complement.has("VB:INF:");
    let object = complement
        .readings
        .iter()
        .any(|r| r.pos.starts_with("NN:Inanim:") && r.pos.ends_with(":V"));
    let location = (verb.lower.ends_with("ся") || verb.lower.ends_with("сь")) && place(tail);
    if !infinitive && !object && !location {
        return None;
    }
    unique(
        verb.readings
            .iter()
            .filter(|r| {
                infinitive
                    || object && r.pos.contains(":TRANS:")
                    || location && r.pos.contains(":INTR:")
            })
            .filter_map(|r| {
                r.pos
                    .rsplit_once(':')
                    .map(|(base, _)| (&r.lemma, format!("{base}:{target}")))
            })
            .flat_map(|(lemma, tag)| lex.generate(lemma, |p| p == tag)),
    )
}

// For одеть/надеть, require the garment itself as direct object. Never
// look past a wearer ("одела сына в шапку") or a preposition, or turn a
// capitalised character name into a piece of clothing.
pub(super) fn garment(verb: &Token, tail: &[Token], lex: &Lexicon) -> Option<(String, usize)> {
    if !verb.lower.starts_with("оде") {
        return None;
    }
    const CLOTHING: &[&str] = &[
        "шапка",
        "шапочка",
        "шляпа",
        "кепка",
        "шлем",
        "берет",
        "капюшон",
        "шарф",
        "платок",
        "варежка",
        "рукавица",
        "перчатка",
        "свитер",
        "пуловер",
        "кофта",
        "жилет",
        "пиджак",
        "куртка",
        "плащ",
        "шуба",
        "дублёнка",
        "костюм",
        "платье",
        "рубашка",
        "майка",
        "футболка",
        "блузка",
        "галстук",
        "юбка",
        "брюки",
        "шорты",
        "джинсы",
        "сапог",
        "ботинок",
        "туфля",
        "кроссовок",
        "носок",
        "чулок",
        "очки",
    ];
    let n = tail
        .iter()
        .take(2)
        .take_while(|t| t.has("ADJ:Posit:") || t.has("ADJ:MPR:"))
        .count();
    let noun = tail.get(n)?;
    if tail[..=n]
        .iter()
        .any(|t| !t.space || !t.raw.starts_with(char::is_lowercase))
    {
        return None;
    }
    if !noun.readings.iter().any(|r| {
        if !r.pos.starts_with("NN:Inanim:")
            || !r.pos.ends_with(":V")
            || !CLOTHING.contains(&r.lemma.as_str())
        {
            return false;
        }
        let target = if r.pos.ends_with(":PL:V") {
            Some("PL")
        } else {
            r.pos.split(':').nth(2)
        };
        tail[..n].iter().all(|a| {
            a.readings.iter().any(|adj| {
                (adj.pos.starts_with("ADJ:Posit:") || adj.pos.starts_with("ADJ:MPR:"))
                    && adj.pos.ends_with(":V")
                    && adj.pos.split(':').nth(2) == target
            })
        })
    }) {
        return None;
    }
    let forms = verb
        .readings
        .iter()
        .filter(|r| r.pos.starts_with("VB:"))
        .filter_map(|r| {
            let lemma = match r.lemma.as_str() {
                "одеть" => "надеть",
                "одевать" => "надевать",
                _ => return None,
            };
            Some(lex.generate(lemma, |p| p == r.pos))
        })
        .flatten();
    let form = unique(forms)?;
    let form = if verb.raw.starts_with(char::is_uppercase) {
        super::title(&form)
    } else {
        form
    };
    Some((form, noun.end))
}

// If the governor can also be a noun, require positive evidence for a
// transitive predicate. A nominative subject has to agree with *that*
// past-tense reading, not just with any analysis of the same word.
fn governs_object(left: &[Token]) -> bool {
    let Some((verb, before)) = left.split_last() else {
        return false;
    };
    verb.readings.iter().any(|r| {
        if !r.pos.starts_with("VB:") || !r.pos.contains(":TRANS:") {
            return false;
        }
        if !verb.has("NN:") {
            return true;
        }
        let before = match before {
            [prior @ .., neg] if neg.lower == "не" && !neg.first => prior,
            _ => before,
        };
        let Some((subject, prefix)) = before.split_last() else {
            return false;
        };
        if !r.pos.starts_with("VB:Past:") || prefix.last().is_some_and(|t| t.has("PREP")) {
            return false;
        }
        let Some((_, target)) = r.pos.rsplit_once(':') else {
            return false;
        };
        match subject.lower.as_str() {
            "я" | "ты" => matches!(target, "Masc" | "Fem"),
            "он" => target == "Masc",
            "она" => target == "Fem",
            "оно" => target == "Neut",
            "мы" | "вы" | "они" => target == "PL",
            _ => subject
                .readings
                .iter()
                .any(|s| super::nominative(s) == Some(target)),
        }
    })
}

// A plural object often also has a singular genitive reading. Select the
// case via its governor before inspecting number; never combine features
// belonging to different readings. Restrict accusatives to inanimate nouns.
pub(super) fn possessive(
    left: &[Token],
    word: &Token,
    noun: &Token,
    lex: &Lexicon,
) -> Option<String> {
    if word.has("ADJ:MPR:PL:") || noun.readings.is_empty() {
        return None;
    }
    let case = if matches!(
        left.last()?.lower.as_str(),
        "о" | "об" | "в" | "во" | "при" | "на"
    ) && noun
        .readings
        .iter()
        .all(|r| r.pos.starts_with("NN:") && r.pos.ends_with(":PL:P"))
    {
        "P"
    } else if governs_object(left)
        // Negation licenses a genitive object. In that position a
        // singular neuter in -ия may look exactly like a plural
        // accusative. Require a genitive of the same gender on both
        // words, not merely an ambiguous ending on the noun.
        && !(left.len() >= 2
            && left[left.len()-2].lower == "не"
            && ["Masc", "Neut", "Fem"].iter().any(|gender|
                word.has(&format!("ADJ:MPR:{gender}:R"))
                    && noun.has(&format!("NN:Inanim:{gender}:Sin:R"))))
        && !noun.has("VB:")
        && noun
            .readings
            .iter()
            .any(|r| r.pos.starts_with("NN:Inanim:") && r.pos.ends_with(":PL:V"))
        && !noun
            .readings
            .iter()
            .any(|r| r.pos.starts_with("NN:") && r.pos.ends_with(":Sin:V"))
    {
        "V"
    } else {
        return None;
    };
    let tag = format!("ADJ:MPR:PL:{case}");
    unique(
        word.readings
            .iter()
            .filter(|r| {
                r.pos.starts_with("ADJ:MPR:")
                    && r.pos.rsplit(':').next() == Some(case)
                    && (case == "P"
                        || matches!(r.lemma.as_str(), "мой" | "наш" | "твой" | "ваш" | "свой"))
            })
            .flat_map(|r| {
                // "мои" and "моих" both analyse as plural accusative.
                // Only the nominative-shaped form agrees with an
                // inanimate object. Confirm that on the same lemma.
                lex.generate(&r.lemma, |p| p == tag)
                    .into_iter()
                    .filter(move |form| {
                        case != "V"
                            || lex
                                .analyze(form)
                                .iter()
                                .any(|a| a.lemma == r.lemma && a.pos == "ADJ:MPR:PL:Nom")
                    })
            }),
    )
}

// The complement of "уверена в ..." can include an agreeing possessor
// or adjective. A locative alone is insufficient: compare a judgement
// ("в своём выборе") with a manner of moving ("в своих движениях").
fn certainty_complement(right: &[Token]) -> bool {
    let [prep, first, rest @ ..] = right else {
        return false;
    };
    if prep.lower != "в" {
        return false;
    }
    if matches!(first.lower.as_str(), "себе" | "нём" | "нем" | "ней" | "них")
        || matches!(first.lower.as_str(), "том" | "этом")
            && rest
                .first()
                .is_none_or(|t| !t.raw.starts_with(char::is_alphabetic))
    {
        return true;
    }
    let is_possessor = matches!(first.lower.as_str(), "его" | "её" | "ее" | "их");
    let (noun, modified) = match rest {
        [head, ..]
            if head.has("NN:")
                && (is_possessor || first.has("ADJ:MPR:") || first.has("ADJ:Posit:")) =>
        {
            (head, true)
        }
        _ => (first, false),
    };
    noun.readings.iter().any(|r| {
        if !r.pos.starts_with("NN:Inanim:")
            || !r.pos.ends_with(":P")
            || !matches!(
                r.lemma.as_str(),
                "правота"
                    | "сила"
                    | "успех"
                    | "выбор"
                    | "победа"
                    | "решение"
                    | "слово"
                    | "результат"
                    | "невиновность"
                    | "безопасность"
                    | "правильность"
                    | "способность"
                    | "будущее"
                    | "надёжность"
                    | "надежность"
                    | "истинность"
            )
        {
            return false;
        }
        if !modified || is_possessor {
            return true;
        }
        let feature = if r.pos.ends_with(":PL:P") {
            "PL"
        } else {
            r.pos.split(':').nth(2).unwrap_or_default()
        };
        first.readings.iter().any(|a| {
            (a.pos.starts_with("ADJ:MPR:") || a.pos.starts_with("ADJ:Posit:"))
                && a.pos.ends_with(":P")
                && a.pos.split(':').nth(2) == Some(feature)
        })
    })
}

// Both spellings exist. Restrict the suggestion to explicit certainty
// complements or a direct yes/no question; never normalise a character
// trait ("Она спокойна и уверенна") or an adverb ("шёл уверенно").
pub(super) fn certainty(left: &[Token], word: &Token, right: &[Token]) -> Option<String> {
    let (form, plural) = match word.lower.as_str() {
        "уверенна" => ("уверена", false),
        "уверенны" => ("уверены", true),
        _ => return None,
    };
    let subject = left.iter().rev().take(4).find(|t| {
        !matches!(
            t.lower.as_str(),
            "не" | "точно" | "действительно" | "вполне" | "была" | "были"
        )
    })?;
    let direct = match subject.lower.as_str() {
        "я" | "ты" if !plural => true,
        "мы" | "вы" if plural => true,
        "она" if !plural => false,
        "они" if plural => false,
        _ => return None,
    };
    if direct && right.first().is_some_and(|t| t.raw == "?")
        || matches!(right, [comma, conj, ..] if comma.raw == "," && conj.lower == "что")
        || certainty_complement(right)
    {
        Some(form.into())
    } else {
        None
    }
}

fn finite(t: &Token) -> bool {
    t.has("VB:Past:") || t.has("VB:Real:") || t.has("VB:Fut:")
}

// Distinguish the gerund "благодаря кого за что" from the preposition.
// This exception may release only the two-word marker ending at 'end'.
pub(super) fn thanking(ts: &[Token], end: usize) -> bool {
    matches!(ts, [word, person, prep, reason, comma, ..]
        if word.lower == "благодаря" && word.has("DPT:")
            && person.end == end
            && person.readings.iter().any(|r| r.pos.starts_with("NN:Anim:") && r.pos.ends_with(":V"))
            && prep.lower == "за"
            && reason.readings.iter().any(|r| r.pos.starts_with("NN:") && r.pos.ends_with(":V"))
            && comma.raw == ",")
}

// Initial causal adjunct directly followed by a personal clause. Do not
// suggest a dative if an animate direct object or a gerund clause is possible.
pub(super) fn initial_dative(
    prep: &Token,
    head: &Token,
    tail: &[Token],
    lex: &Lexicon,
) -> Option<String> {
    if prep.lower != "благодаря"
        || !prep.has("PREP")
        || head.raw != head.lower
        || head.readings.iter().any(|r| {
            !r.pos.starts_with("NN:Inanim:")
                || !r.pos.ends_with(":Sin:Nom") && !r.pos.ends_with(":Sin:V")
        })
    {
        return None;
    }
    let personal = |t: &Token| {
        t.readings
            .iter()
            .any(|r| r.pos.starts_with("PNN:") && r.pos.contains(":Nom:"))
    };
    if !matches!(tail,[subj,verb,..] if personal(subj) && finite(verb))
        && !matches!(tail,[dep,subj,verb,..] if genitive_dependent(std::slice::from_ref(dep)) && personal(subj) && finite(verb))
    {
        return None;
    }
    unique(
        head.readings
            .iter()
            .filter_map(|r| {
                let (base, _) = r.pos.rsplit_once(':')?;
                Some((&r.lemma, format!("{base}:D")))
            })
            .flat_map(|(lemma, tag)| lex.generate(lemma, |p| p == tag)),
    )
}

// A dative experiencer + isolated reflexive + a complete, agreeing
// nominal subject licenses a finite third person, not an infinitive.
pub(super) fn nominal_reflexive(
    receiver: &Token,
    word: &Token,
    tail: &[Token],
    lex: &Lexicon,
) -> Option<String> {
    if !word.has("VB:INF:INTR:")
        || !receiver
            .readings
            .iter()
            .any(|r| r.pos.starts_with("PNN:") && r.pos.contains(":D:"))
    {
        return None;
    }
    let end = tail
        .iter()
        .rposition(|t| !matches!(t.raw, "." | "?" | "!" | "…" | "»" | "”"))?;
    let (head, modifiers) = tail[..=end].split_last()?;
    if modifiers.len() > 2 || head.has("VB:") || head.raw != head.lower {
        return None;
    }
    let target = unique(
        head.readings
            .iter()
            .filter_map(super::nominative)
            .map(str::to_owned),
    )?;
    if !modifiers.iter().all(|a| {
        super::exact(a, &format!("ADJ:MPR:{target}:Nom"))
            || super::exact(a, &format!("ADJ:Posit:{target}:Nom"))
    }) {
        return None;
    }
    let suffix = if target == "PL" { ":PL:P3" } else { ":Sin:P3" };
    unique(
        word.readings
            .iter()
            .filter(|r| {
                r.pos.starts_with("VB:INF:INTR:")
                    && matches!(
                        r.lemma.as_str(),
                        "нравиться" | "понравиться" | "сниться" | "присниться"
                    )
            })
            .flat_map(|r| {
                lex.generate(&r.lemma, |p| {
                    (p.starts_with("VB:Real:") || p.starts_with("VB:Fut:")) && p.ends_with(suffix)
                })
            }),
    )
}

// An overt subject and a past form distinguish finite purpose clauses
// from a bare wish or an intensifier such as "не то чтобы".
fn finite_purpose(left: &[Token], right: &[Token]) -> bool {
    let (Some(head), [subject, rest @ ..]) = (left.last(), right) else {
        return false;
    };
    let predicate = match rest {
        [not, verb, ..] if not.lower == "не" => verb,
        [verb, ..] => verb,
        _ => return false,
    };
    finite(head)
        && subject.readings.iter().any(|r| {
            (r.pos.starts_with("NN:") || r.pos.starts_with("PNN:"))
                && r.pos.split(':').any(|p| p == "Nom")
        })
        && predicate.has("VB:Past:")
}

fn causal(left: &[Token], right: &[Token]) -> bool {
    let [that, rest @ ..] = right else {
        return false;
    };
    if that.lower != "что" || !that.space {
        return false;
    }
    // Don't split "не потому, что", "именно потому, что", etc.
    let Some(head) = left.last() else {
        return false;
    };
    if matches!(
        head.lower.as_str(),
        "не" | "и"
            | "только"
            | "лишь"
            | "вот"
            | "именно"
            | "просто"
            | "ещё"
            | "еще"
            | "уже"
            | "даже"
            | "исключительно"
            | "как"
            | "раз"
            | "ведь"
            | "же"
            | "а"
            | "но"
            | "особенно"
            | "прежде"
    ) {
        return false;
    }
    let predicate = |w: &Token| finite(w) && !w.has("NN:");
    let word = |w: &&Token| w.raw.chars().all(char::is_alphabetic);
    left.iter().rev().take(7).take_while(word).any(predicate)
        && rest.iter().take(7).take_while(word).any(predicate)
}

fn purpose(left: &[Token], right: &[Token]) -> bool {
    // The existing XML rule handles a bare infinitive. Look for a negated
    // infinitive after a complete clause, never a bare wish or a component
    // of a compound conjunction ("не то чтобы", "для того чтобы").
    if !matches!(right, [negative, verb, ..] if negative.lower=="не" && verb.has("VB:INF:")) {
        return false;
    }
    for t in left.iter().rev().take(6) {
        if !t.raw.starts_with(char::is_alphabetic)
            || t.has("CONJ")
            || matches!(
                t.lower.as_str(),
                "не" | "то"
                    | "того"
                    | "тем"
                    | "так"
                    | "только"
                    | "затем"
                    | "зато"
                    | "лишь"
                    | "просто"
                    | "именно"
                    | "уж"
            )
        {
            break;
        }
        if finite(t) || t.has("VB:IMP:") {
            return true;
        }
    }
    false
}

fn controlled_infinitive(left: &[Token]) -> bool {
    let governor = match left {
        [.., modal, negation, _] if negation.lower == "не" => modal,
        [.., modal, _] => modal,
        _ => return false,
    };
    governor.readings.iter().any(|r| {
        (r.pos.starts_with("VB:Past:")
            || r.pos.starts_with("VB:Real:")
            || r.pos.starts_with("VB:Fut:"))
            && matches!(
                r.lemma.as_str(),
                "мочь"
                    | "смочь"
                    | "хотеть"
                    | "захотеть"
                    | "пытаться"
                    | "попытаться"
                    | "стараться"
                    | "постараться"
                    | "суметь"
                    | "решить"
            )
    })
}

// "Что попало" can mean "anything", but "что попало в глаз" is
// a clause. Use the same distinction on both sides of a comma repair.
pub(super) fn literal_popalo(right: &[Token]) -> bool {
    let [question, past, next, tail @ ..] = right else {
        return false;
    };
    if past.lower != "попало" || past.last || question.last {
        return false;
    }
    match question.lower.as_str() {
        "что" => {
            matches!(
                next.lower.as_str(),
                "в" | "во" | "на" | "под" | "за" | "к" | "ко" | "между"
            ) && !next.last
                && tail.first().is_some_and(|object| {
                    object.has("NN:") || object.has("PNN:") || object.has("ADJ:")
                })
        }
        "куда" | "откуда" | "где" | "когда" => right[2..]
            .iter()
            .take(3)
            .take_while(|t| !t.first && t.raw.starts_with(char::is_alphabetic))
            .any(|t| {
                t.readings
                    .iter()
                    .any(|r| r.pos.starts_with("NN:") && r.pos.ends_with(":Neut:Sin:Nom"))
            }),
        _ => false,
    }
}

// An indirect question may have no finite predicate ("куда мне идти").
// Keep the infinitive adjacent apart from a dative experiencer, rather
// than scanning ahead past idioms like "что угодно" or "как следует".
fn infinitive_question(conj: &Token, tail: &[Token]) -> bool {
    if !matches!(
        conj.lower.as_str(),
        "что" | "где" | "куда" | "откуда" | "когда" | "зачем" | "как"
    ) {
        return false;
    }
    let tail = match tail {
        [pronoun, rest @ ..]
            if pronoun
                .readings
                .iter()
                .any(|r| r.pos.starts_with("PNN:") && r.pos.contains(":D:")) =>
        {
            rest
        }
        _ => tail,
    };
    tail.first()
        .is_some_and(|t| t.has("VB:INF:") && !(conj.lower == "как" && t.lower == "есть"))
}

// A time clause need not be governed by a verb of thought or speech.
// Require its own agreeing subject, rather than treating a second
// finite verb as sufficient ("приходил когда хотел").
fn temporal_subject(verb: &Token, modifier: Option<&Token>, subject: &Token) -> bool {
    if !finite(verb) || subject.has("VB:") {
        return false;
    }
    subject
        .readings
        .iter()
        .filter_map(super::nominative)
        .any(|feature| {
            if modifier.is_some_and(|t| !super::exact(t, &format!("ADJ:Posit:{feature}:Nom"))) {
                return false;
            }
            verb.readings.iter().any(|r| {
                if r.pos.starts_with("VB:Past:") {
                    r.pos.rsplit(':').next() == Some(feature)
                } else {
                    (r.pos.starts_with("VB:Real:") || r.pos.starts_with("VB:Fut:"))
                        && r.pos
                            .ends_with(if feature == "PL" { ":PL:P3" } else { ":Sin:P3" })
                }
            })
        })
}

fn temporal_clause(head: &Token, tail: &[Token]) -> bool {
    let [a, b, rest @ ..] = tail else {
        return false;
    };
    finite(head)
        && !head.has("NN:")
        && (temporal_subject(a, None, b)
            || temporal_subject(b, None, a)
            || rest.first().is_some_and(|c| {
                temporal_subject(a, Some(b), c) || temporal_subject(c, Some(a), b)
            }))
}

// Two finite predicates in the temporal pair "едва ... как ...".
// A bare comparison or an adverbial "как только" is not the second clause.
fn successive_events(left: &[Token], tail: &[Token]) -> bool {
    let [intro, subject, past] = left else {
        return false;
    };
    intro.lower == "едва"
        && (subject.has("NN:") || subject.has("PNN:"))
        && subject.readings.iter().any(|r| r.pos.contains(":Nom"))
        && past.has("VB:Past:")
        && !tail.first().is_some_and(|t| {
            matches!(
                t.lower.as_str(),
                "будто" | "раз" | "только" | "всегда" | "обычно"
            )
        })
        && tail
            .iter()
            .take(5)
            .take_while(|t| t.raw.starts_with(char::is_alphabetic))
            .any(|t| t.has("VB:Past:") && !t.has("NN:"))
}

pub(super) fn needs_comma(left: &[Token], right: &[Token]) -> bool {
    let (Some(head), [conj, tail @ ..]) = (left.last(), right) else {
        return false;
    };
    match conj.lower.as_str() {
        "чтобы" | "чтоб" => return finite_purpose(left, tail) || purpose(left, tail),
        "потому" => return causal(left, tail),
        "как" if successive_events(left, tail) => return true,
        "как" => {}
        "что" | "почему" | "отчего" | "где" | "куда" | "откуда" | "зачем" | "когда" =>
            {}
        _ => return false,
    }
    // A correlative pronoun is not by itself a clause. A finite verb
    // or an infinitive must follow ("о том, куда идти"). Exclude readings
    // such as "как раз" and comparisons that repeat the preposition.
    let correlative = matches!(left, [.., prep, pronoun]
        if prep.lower == "о" && pronoun.raw == "том"
            && pronoun.readings.iter().any(|r| r.lemma == "тот" && r.pos == "ADJ:MPR:Neut:P"));
    if tail.first().is_some_and(|t| t.lower == "попало") && !literal_popalo(right) {
        return false;
    }
    if conj.lower == "когда" && temporal_clause(head, tail) {
        return true;
    }
    let question = infinitive_question(conj, tail);
    if !question
        && conj.lower == "как"
        && (!correlative
            || tail.first().is_some_and(|t| {
                matches!(
                    t.lower.as_str(),
                    "о" | "об"
                        | "обо"
                        | "раз"
                        | "следует"
                        | "полагается"
                        | "всегда"
                        | "обычно"
                )
            }))
    {
        return false;
    }
    let verb = head.readings.iter().any(|r| {
        r.pos.starts_with("VB:")
            && (!r.pos.starts_with("VB:INF:") || controlled_infinitive(left))
            && matches!(
                r.lemma.as_str(),
                "сказать"
                    | "сообщить"
                    | "думать"
                    | "подумать"
                    | "знать"
                    | "узнать"
                    | "понять"
                    | "понимать"
                    | "спрашивать"
                    | "спросить"
                    | "решить"
                    | "увидеть"
                    | "чувствовать"
                    | "почувствовать"
                    | "казаться"
                    | "считать"
                    | "помнить"
                    | "вспомнить"
                    | "вспоминать"
                    | "забыть"
                    | "передать"
                    | "признаться"
                    | "предположить"
                    | "объяснить"
                    | "надеяться"
                    | "заметить"
                    | "услышать"
            )
    });
    if verb && question {
        return true;
    }
    let governs = correlative
        || verb
        || conj.lower == "где"
            && head.readings.iter().any(|r| {
                r.pos.starts_with("NN:")
                    && matches!(
                        r.lemma.as_str(),
                        "место"
                            | "город"
                            | "деревня"
                            | "страна"
                            | "комната"
                            | "дом"
                            | "улица"
                            | "станция"
                    )
            });
    governs
        && tail
            .iter()
            .take(6)
            .take_while(|t| {
                t.raw.starts_with(char::is_alphabetic)
                    && !matches!(
                        t.lower.as_str(),
                        "ли" | "угодно" | "именно" | "за" | "такое" | "хочешь"
                    )
            })
            .any(|t| finite(t) || t.has("ADJ:Short:") || correlative && t.has("VB:INF:"))
}
