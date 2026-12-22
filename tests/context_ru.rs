//! Context narrows a reading only when the local construction licenses it.
use languagerule::{tokenize, Packs};
use std::{env, path::Path};

#[test]
fn introductory_phrases_and_fronted_objects_need_an_independent_subject() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), Some("ru"), false).unwrap();
    let pack = packs.by_code("ru").unwrap();
    let lex = &pack.lexicon;
    let engine = pack.checker.as_ref().unwrap();
    let check = |text| {
        engine
            .check(text, &Default::default(), &Default::default())
            .unwrap()
    };
    for (text, word, tag) in [
        (
            "К сожалению, лежащая здесь книга пропала.",
            "сожалению",
            "PARENTHESIS",
        ),
        (
            "К счастью, оставшиеся здесь люди вернулись.",
            "счастью",
            "PARENTHESIS",
        ),
        (
            "Они прочитали рассказ и письмо отправили нам.",
            "письмо",
            ":Sin:V",
        ),
        ("Мы забрали пакет и ответ передали им.", "ответ", ":Sin:V"),
        (
            "Вы написали ответ и конверт передали брату.",
            "конверт",
            ":Sin:V",
        ),
        ("Они забрали пакет и ответ передали.", "ответ", ":Sin:V"),
    ] {
        let tokens = tokenize(lex, text);
        let head = tokens.iter().find(|t| t.raw == word).unwrap();
        assert_eq!(head.original_readings(), lex.analyze(word), "{text}");
        assert!(
            !head.readings.is_empty() && head.readings.iter().all(|r| r.pos.ends_with(tag)),
            "{text}: {head:?}"
        );
        let hits = check(text);
        assert!(hits.is_empty(), "{text}: {hits:?}");
    }
    for (text, word, id) in [
        (
            "Я подошёл к собаке, лежащая рядом с воротами.",
            "собаке",
            "Soglasovanie_NN_PT_2",
        ),
        (
            "К ребёнку, живущая здесь давно, пришли друзья.",
            "ребёнку",
            "Soglasovanie_NN_PT_2",
        ),
        (
            "Они передали письмо и солдаты бросили оружие.",
            "солдаты",
            "Prep_i",
        ),
        (
            "Они прислали ответ и пакет получил курьер.",
            "пакет",
            "Prep_i",
        ),
        (
            "Мы прочли письмо и пакет передали курьеры.",
            "пакет",
            "Prep_i",
        ),
    ] {
        let tokens = tokenize(lex, text);
        let head = tokens.iter().find(|t| t.raw == word).unwrap();
        let mut expected = lex.analyze(word);
        assert_eq!(head.original_readings(), expected, "{text}");
        // The native preposition pass already selects dative after к.
        if id == "Soglasovanie_NN_PT_2" {
            expected.retain(|r| r.pos.ends_with(":D"));
        }
        assert_eq!(head.readings, expected, "{text}");
        let hits = check(text);
        assert!(hits.iter().any(|m| m.rule.id == id), "{text}: {hits:?}");
    }
    for text in [
        "Она стремится к счастью, которое ей обещали.",
        "К счастью, оставшаяся здесь люди вернулись.",
        "К счастью. Лежащая здесь книга пропала.",
    ] {
        let tokens = tokenize(lex, text);
        let head = tokens.iter().find(|t| t.raw == "счастью").unwrap();
        assert_eq!(head.readings, lex.analyze("счастью"), "{text}");
    }
}

#[test]
fn russian_governors_resolve_case_and_homographs_without_changing_the_dictionary() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), Some("ru"), false).unwrap();
    let ru = &packs.by_code("ru").unwrap().lexicon;
    for (text, word, prefix, suffix) in [
        (
            "Чугунная печь остыла за сутки.",
            "печь",
            "NN:Inanim:",
            ":Nom",
        ),
        (
            "Чугунная печь остыла за сутки.",
            "остыла",
            "VB:Past:INTR:",
            ":Fem",
        ),
        ("Тёплая печь остыла за час.", "час", "NN:Inanim:", ":V"),
        ("Коробка лежала в шкафу.", "Коробка", "NN:Inanim:", ":Nom"),
        ("Коробка лежала в шкафу.", "лежала", "VB:Past:INTR:", ":Fem"),
        ("Подруга стояла у окна.", "стояла", "VB:Past:INTR:", ":Fem"),
        ("Острая пила лежит на полке.", "пила", "NN:Inanim:", ":Nom"),
        ("Старая пила лежала в сарае.", "пила", "NN:Inanim:", ":Nom"),
        (
            "Старая пила лежала в сарае.",
            "лежала",
            "VB:Past:INTR:",
            ":Fem",
        ),
        ("Сестра посмотрела в окно.", "окно", "NN:Inanim:", ":V"),
        ("Рядом с ним сидела кошка.", "ним", "PNN:", ":T:P3"),
        ("Рядом с ней расцвели маки.", "ней", "PNN:", ":T:P3"),
        ("Рядом с полем шумит лес.", "полем", "NN:Inanim:", ":T"),
        ("Над полем летели птицы.", "полем", "NN:Inanim:", ":T"),
        ("У школы ждут родители.", "школы", "NN:Inanim:", ":R"),
        ("От жидкого мыла остался запах.", "мыла", "NN:Inanim:", ":R"),
        (
            "От белого душистого мыла остался запах.",
            "мыла",
            "NN:Inanim:",
            ":R",
        ),
        ("Сестра решила снова печь хлеб.", "печь", "VB:INF:", ""),
        ("Вместо острого жала виден шип.", "жала", "NN:Inanim:", ":R"),
        ("Старики стали тише.", "стали", "VB:Past:", ":PL"),
        ("Друзья стали играть.", "стали", "VB:Past:", ":PL"),
        ("Бабушка решила печь хлеб.", "печь", "VB:INF:", ""),
        ("Река начала течь быстрее.", "течь", "VB:INF:", ""),
        ("Нам пришлось вести урок.", "вести", "VB:INF:", ""),
        ("Ключ мог пропасть.", "пропасть", "VB:INF:", ""),
        ("Сосед затопил печь.", "печь", "NN:Inanim:", ":V"),
        ("Матрос заметил течь.", "течь", "NN:Inanim:", ":V"),
        (
            "Под ногами разверзлась пропасть.",
            "пропасть",
            "NN:Inanim:",
            ":Nom",
        ),
    ] {
        let ts = tokenize(ru, text);
        let token = ts.iter().find(|t| t.raw == word).unwrap();
        let raw = ru.analyze(word);
        assert_eq!(token.original_readings(), raw, "{text}");
        assert!(
            !token.readings.is_empty() && token.readings.len() < raw.len(),
            "{text}: {token:?}"
        );
        assert!(
            token
                .readings
                .iter()
                .all(|r| raw.contains(r) && r.pos.starts_with(prefix) && r.pos.ends_with(suffix)),
            "{text}: {token:?}"
        );
    }
    // Movement and location can license different cases. Keep both,
    // but no longer treat the prepositional complement as a new subject.
    for text in ["Они глядели на море.", "Сестра вышла в поле."] {
        let ts = tokenize(ru, text);
        let head = &ts[3];
        assert!(head
            .original_readings()
            .iter()
            .any(|r| r.pos.ends_with(":Nom")));
        assert!(
            head.readings.iter().any(|r| r.pos.ends_with(":P")),
            "{text}"
        );
        assert!(
            head.readings.iter().any(|r| r.pos.ends_with(":V")),
            "{text}"
        );
        assert!(
            head.readings.iter().all(|r| !r.pos.ends_with(":Nom")),
            "{text}"
        );
    }
    for (text, word) in [
        ("Бабушка пила молоко.", "пила"),
        ("Старая пила воду.", "пила"),
        ("Старая пила. Лежала в шкафу.", "пила"),
        ("Эта доска лежала.", "лежала"),
        ("Водитель стояла в очереди.", "стояла"),
        ("Староста стояла на улице.", "стояла"),
        ("С ней мы ушли домой.", "ней"),
        ("Поля заросли травой.", "Поля"),
        ("Вдали блестели крыши школы.", "школы"),
        ("Ребята полем бегут.", "полем"),
        ("Мы полем грядки.", "полем"),
        ("Заказали листы стали.", "стали"),
        ("Остались вести из дома.", "вести"),
        ("Она любила печь.", "печь"),
        ("Он мог.\n\nПропасть была глубока.", "Пропасть"),
        ("Решили: печь нужна новая.", "печь"),
        ("Рядом с ними море.", "море"),
    ] {
        let ts = tokenize(ru, text);
        let token = ts.iter().find(|t| t.raw == word).unwrap();
        assert_eq!(token.readings, ru.analyze(word), "{text}");
    }
}
