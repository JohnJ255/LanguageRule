use languagerule::{Checker, Language, Lexicon};
use std::{collections::HashSet, path::Path, sync::Arc};

#[test]
fn approximations_agree_and_only_fixed_components_survive_inflection() {
    let data = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let checker = Checker::load(
        root,
        Arc::new(Lexicon::load(root, Language::Russian).unwrap()),
    )
    .unwrap();
    let issues = |text: &str| {
        checker
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap()
            .into_iter()
            .filter(|m| m.rule.id == "MORFOLOGIK_RULE_RU_RU")
            .collect::<Vec<_>>()
    };
    for text in [
        "Это займёт два-три месяца.",
        "От двух‑трёх дней до недели.",
        "Я поговорил с двумя-тремя друзьями.",
        "Здесь одна-две страницы.",
        "Прошла неделя-другая.",
        "Он прожил там неделю-другую.",
        "Останемся на день-два.",
        "Мы встретились с рок-музыкантами.",
        "Они стали рок-гитаристами.",
        "Они спорили о дресс-кодах.",
        "Часы стояли в колл-центре.",
        "Он изучал марксистско-ленинскую теорию.",
        "У неё светло-карие глаза.",
        "Вышли к тёмным-претёмным воротам.",
        "Под старым‑престарым мостом.",
        "За чёрным-пречёрным лесом.",
        "Она отвечала полушутя-полусерьёзно.",
        "Читал полулёжа-полусидя.",
        "Они разглядели-таки тропу.",
        "Удастся-таки найти выход.",
        "Мы успеем-таки к поезду.",
        "А ключи-то нашлись.",
        "Примите одно-единственное условие.",
        "Обменялись одной-единственной фразой.",
        "Жила-была в деревне старушка.",
        "Дети вернулись живы-здоровы.",
        "Он прочёл страницу-другую.",
        "Они взяли стаканчик-другой.",
        "У ворот открылись мини-пекарни.",
        "Заказали мини-пиццу.",
        "Участники рок-фестивалей опоздали.",
        "Брат играет на бас-гитаре.",
        "Мы читали на интернет-платформе.",
        "Вставьте сим-карту.",
        "Пришли фанаты инди-игр.",
        "Участники вики-проектов встретились.",
    ] {
        let found = issues(text);
        assert!(found.is_empty(), "{text}: {found:?}");
    }
    for word in [
        "два-трёх",
        "двух-три",
        "одна-два",
        "два-трии",
        "неделю-другой",
        "час-другую",
        "неделя-два",
        "колл-центтре",
        "рок-музыканттами",
        "дрес-кодами",
        "светло-карии",
        "чёрным-пречёрную",
        "чёрным-пречернм",
        "бёрёза-пребёрёза",
        "тёмные-притёмные",
        "домом-предомом",
        "полулёжа-полусиддяя",
        "полушутя-полустула",
        "полу-полушутя",
        "ключии-то",
        "мы-таки",
        "найддёт-таки",
        "одно-единственная",
        "одной-единственным",
        "жили-была",
        "жила-были",
        "живы-здорова",
        "стаканчик-другая",
        "страницу-другое",
        "мини-бежали",
        "мини-пекарнни",
        "интернет-палтформе",
        "бас-гитрае",
        "рок-кастрюля",
        "блюз-кастрюля",
        "джаз-сковорода",
        "вице-окно",
    ] {
        let prefix = "🙂 Слово ";
        let found = issues(&format!("{prefix}{word}."));
        assert_eq!(found.len(), 1, "{word}: {found:?}");
        assert_eq!(
            (found[0].offset, found[0].length),
            (prefix.encode_utf16().count(), word.encode_utf16().count()),
            "{word}"
        );
    }
}

#[test]
fn russian_particle_repairs_use_local_agreement_and_names_require_whole_stems() {
    let data = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    // Include the local prose rules: they take priority over generic spelling.
    let packs =
        languagerule::Packs::load(root, &root.join("languages"), Some("ru"), false).unwrap();
    let checker = packs.by_code("ru").unwrap().checker.as_ref().unwrap();
    let check = |t: &str| checker.check(t, &HashSet::new(), &HashSet::new()).unwrap();
    for (id, prefix, bad, good, suffix) in [
        (
            "LR_RU_PARTICLE_BOUNDARY",
            "🙂 Принеси ",
            "что нибудь-почитать",
            "что-нибудь почитать",
            ".",
        ),
        (
            "LR_RU_PARTICLE_BOUNDARY",
            "Выбери ",
            "какое нибудь‑время",
            "какое‑нибудь время",
            ".",
        ),
        (
            "LR_RU_PARTICLE_BOUNDARY",
            "",
            "Когда нибудь-увидимся",
            "Когда-нибудь увидимся",
            ".",
        ),
        (
            "MORFOLOGIK_RULE_RU_RU",
            "🙂 Нужны ",
            "каки-либо",
            "какие-либо",
            " документы.",
        ),
        (
            "MORFOLOGIK_RULE_RU_RU",
            "Есть ",
            "каки-либо",
            "какие-либо",
            " вопросы?",
        ),
        (
            "MORFOLOGIK_RULE_RU_RU",
            "Это ",
            "как-раз",
            "как раз",
            " наша дорога.",
        ),
        ("LR_RU_VSE_RAVNO", "Им ", "всё-равно", "всё равно", "."),
        (
            "RU_COMPOUNDS",
            "🙂 Я вернулся из ",
            "Нью Йорка",
            "Нью-Йорка",
            ".",
        ),
        (
            "RU_COMPOUNDS",
            "Они ждали нас в ",
            "Санкт Петербурге",
            "Санкт-Петербурге",
            ".",
        ),
        (
            "Comma_before_kak",
            "Он извивался",
            ", как змея.",
            " как змея.",
            "",
        ),
    ] {
        let text = format!("{prefix}{bad}{suffix}");
        let hits = check(&text);
        let offset = prefix.encode_utf16().count();
        let hit = hits
            .iter()
            .find(|m| m.rule.id == id && m.offset == offset)
            .unwrap_or_else(|| panic!("{text}: {hits:?}"));
        assert_eq!(hit.length, bad.encode_utf16().count(), "{text}");
        assert_eq!(hit.replacements[0].value, good, "{text}: {hits:?}");
        assert!(
            !check(&format!("{prefix}{good}{suffix}"))
                .iter()
                .any(|m| m.rule.id == id && m.offset == offset),
            "{text}"
        );
        assert!(checker
            .check(&text, &HashSet::from([id]), &HashSet::new())
            .unwrap()
            .iter()
            .all(|m| m.rule.id != id));
    }
    for text in [
        "Санкт Николай спит.",
        "Нью\nЙорк",
        "Курс вёл Иван Петров.",
        "Рядом с Нью Домом.",
        "Блики плыли по воде, как огоньки.",
        "Письма летели из окна, как листья.",
    ] {
        let hits = check(text);
        assert!(
            hits.iter()
                .all(|m| !matches!(m.rule.id.as_str(), "RU_COMPOUNDS" | "Comma_before_kak")),
            "{text}: {hits:?}"
        );
    }
    for text in [
        "Потом нибудь-завтра.",
        "Что нибудь-почиттаать?",
        "Какая\nнибудь-песня?",
    ] {
        assert!(
            check(text)
                .iter()
                .all(|m| m.rule.id != "LR_RU_PARTICLE_BOUNDARY"),
            "{text}"
        );
    }
    let hits = checker
        .check(
            "Мы в Нью Йорке.",
            &HashSet::new(),
            &HashSet::from(["нью".to_owned()]),
        )
        .unwrap();
    assert!(hits.iter().all(|m| m.rule.id != "RU_COMPOUNDS"));
}
