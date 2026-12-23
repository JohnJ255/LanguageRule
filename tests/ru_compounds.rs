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
