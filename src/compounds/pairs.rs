//! Productive Russian constructions whose two sides play different roles.
use super::{common, Lexicon, Reading, Token};

pub(super) fn genre(part: &str) -> bool {
    matches!(
        part,
        "рок" | "джаз" | "поп" | "кантри" | "панк" | "фолк" | "инди" | "блюз" | "диско"
    )
}

pub(super) fn modifier(part: &str) -> bool {
    matches!(
        part,
        "мини"
            | "макси"
            | "экс"
            | "вице"
            | "интернет"
            | "веб"
            | "вики"
            | "аниме"
            | "бас"
            | "сим"
    ) || genre(part)
}

// The head carries all inflection. The music and network terms need
// a suitable head, not just any recognised word on the right.
pub(super) fn fixed_modifier(part: &str, head: &str) -> bool {
    match part {
        "мини" | "макси" => true,
        "вице" | "экс" => matches!(
            head,
            "президент"
                | "премьер"
                | "министр"
                | "адмирал"
                | "мэр"
                | "директор"
                | "губернатор"
                | "спикер"
                | "канцлер"
                | "чемпион"
                | "консул"
                | "капитан"
        ),
        _ if genre(part) => {
            matches!(
                head,
                "музыка"
                    | "баллада"
                    | "ансамбль"
                    | "индустрия"
                    | "композиция"
                    | "направление"
                    | "оркестр"
                    | "коллектив"
                    | "дуэт"
                    | "хор"
                    | "исполнительница"
                    | "гитарист"
                    | "гитаристка"
                    | "вокалист"
                    | "вокалистка"
                    | "музыкант"
                    | "музыкантша"
                    | "барабанщик"
                    | "певец"
                    | "певица"
                    | "альбом"
                    | "фестиваль"
                    | "концерт"
                    | "группа"
                    | "сцена"
                    | "клуб"
                    | "фанат"
                    | "кумир"
                    | "опера"
                    | "песня"
                    | "звезда"
                    | "культура"
                    | "хит"
                    | "исполнитель"
            ) || part == "инди" && matches!(head, "игра" | "проект" | "разработчик" | "студия")
        }
        "бас" => matches!(
            head,
            "гитара" | "гитарист" | "гитаристка" | "партия" | "кларнет"
        ),
        "интернет" | "веб" | "вики" => matches!(
            head,
            "сайт"
                | "страница"
                | "приложение"
                | "сервис"
                | "проект"
                | "платформа"
                | "ресурс"
                | "портал"
                | "адрес"
                | "версия"
                | "магазин"
                | "клуб"
                | "дневник"
                | "сервер"
                | "издание"
                | "форум"
                | "сообщество"
                | "пользователь"
                | "курс"
                | "журнал"
                | "камера"
                | "словарь"
                | "библиотека"
                | "карта"
                | "доступ"
                | "провайдер"
        ),
        "аниме" => matches!(
            head,
            "сериал" | "герой" | "персонаж" | "фильм" | "студия" | "фестиваль"
        ),
        "сим" => head == "карта",
        _ => false,
    }
}

pub(super) fn parallel(a: &Reading, b: &Reading) -> bool {
    let same = |left: &str, right: &str| {
        a.pos
            .strip_prefix(left)
            .is_some_and(|tags| !tags.is_empty() && b.pos.strip_prefix(right) == Some(tags))
    };
    match (a.lemma.as_str(), b.lemma.as_str()) {
        ("один", "единственный") => same("ADJ:MPR:", "ADJ:Posit:"),
        ("жить", "быть") => same("VB:Past:INTR:IMPFV:", "VB:Past:INTR:IMPFV:"),
        ("живой", "здоровый") => {
            same("ADJ:Short:", "ADJ:Short:") || same("ADJ:Posit:", "ADJ:Posit:")
        }
        (_, "другой") => {
            // One or two of an item. The nominal restricts the second
            // component to its own singular, gender and case reading.
            let Some(features) = a.pos.strip_prefix("NN:Inanim:") else {
                return false;
            };
            let Some((gender, case)) = features.split_once(":Sin:") else {
                return false;
            };
            b.pos
                .strip_prefix("ADJ:MPR:")
                .and_then(|s| s.split_once(':'))
                == Some((gender, case))
        }
        _ => false,
    }
}

// An adverb and a plural determiner can both be one edit away.
// Reorder existing suggestions only in this occurrence before a noun.
// Never use an unrelated reading of an ambiguous noun/verb to rank.
pub(crate) fn rank_particle(lex: &Lexicon, raw: &str, head: &Token, choices: &mut [String]) {
    let Some((_, tail)) = raw.split_once('-') else {
        return;
    };
    if !matches!(tail, "нибудь" | "либо" | "то")
        || choices.len() < 2
        || head.first
        || head.has("VB:")
        || !head.has("NN:")
    {
        return;
    }
    let agrees = |candidate: &str| {
        if !candidate.ends_with(tail) {
            return false;
        }
        lex.analyze(candidate).iter().any(|r| {
            let Some((gender, case)) = r
                .pos
                .strip_prefix("ADJ:MPR:")
                .and_then(|s| s.split_once(':'))
            else {
                return false;
            };
            head.readings.iter().any(|n| {
                if !common(&n.pos) {
                    return false;
                }
                let Some((base, ncase)) = n.pos.rsplit_once(':') else {
                    return false;
                };
                if case != ncase {
                    return false;
                }
                if gender == "PL" {
                    return base.ends_with(":PL");
                }
                base.strip_suffix(":Sin")
                    .and_then(|b| b.rsplit_once(':'))
                    .is_some_and(|(_, g)| g == gender)
            })
        })
    };
    if let Some(i) = choices.iter().position(|s| agrees(s)) {
        choices[..=i].rotate_right(1);
    }
}
