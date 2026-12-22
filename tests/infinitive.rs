//! A valid third-person form is only an error with evidence of object control.
use languagerule::Packs;
use std::{collections::HashSet, env, path::Path};

#[test]
fn reflexive_infinitive_requires_a_governed_object_and_the_same_lemma() {
    const ID: &str = "LR_RU_CONTROLLED_INFINITIVE";
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let path = Path::new(&root);
    let packs = Packs::load(path, &path.join("languages"), Some("ru"), false).unwrap();
    let ru = packs.by_code("ru").unwrap().checker.as_ref().unwrap();
    let check = |text: &str, disabled: &[&str]| {
        ru.check(text, &disabled.iter().copied().collect(), &HashSet::new())
            .unwrap()
    };

    for (prefix, bad, suffix, good) in [
        (
            "Девушка попросила супруга ",
            "остановится",
            " у ворот.",
            "остановиться",
        ),
        (
            "Дедушка убедил внука ",
            "встретится",
            " у входа.",
            "встретиться",
        ),
        ("Сосед попросил внука ", "вернутся", " домой.", "вернуться"),
        ("Я попросил его ", "вернутся", " к ужину.", "вернуться"),
        (
            "🙂 Она уговорила подругу ",
            "остановится",
            ".",
            "остановиться",
        ),
        ("Прошу вас не ", "торопится", " с ответом.", "торопиться"),
        ("Попроси её поскорее ", "вернутся", " домой.", "вернуться"),
        ("Ты убедил Анну ", "встретится", " с нами?", "встретиться"),
        (
            "Мы заставили детей ",
            "готовится",
            " к уроку.",
            "готовиться",
        ),
        ("Он велел мне ", "обернутся", ".", "обернуться"),
        ("Она посоветовала ему ", "учится", " дальше.", "учиться"),
        ("Врач разрешил сыну ", "садится", " за руль.", "садиться"),
        ("Я приказал им немедленно ", "явится", ".", "явиться"),
    ] {
        let text = format!("{prefix}{bad}{suffix}");
        let hits = check(&text, &[]);
        let mut issues = hits.iter().filter(|m| m.rule.id == ID);
        let issue = issues.next().unwrap_or_else(|| panic!("{text}: {hits:?}"));
        assert!(issues.next().is_none(), "{text}: {hits:?}");
        assert_eq!(
            (issue.offset, issue.length),
            (prefix.encode_utf16().count(), bad.encode_utf16().count())
        );
        assert_eq!(issue.replacements.len(), 1);
        assert_eq!(issue.replacements[0].value, good);
        let clean = format!("{prefix}{good}{suffix}");
        assert!(
            check(&clean, &[]).iter().all(|m| m.rule.id != ID),
            "{clean}"
        );
        assert!(check(&text, &[ID]).iter().all(|m| m.rule.id != ID));
    }

    for text in [
        "Его попросила супруга остановиться у моста.",
        "Попросил супруга остановится у дома.",
        "Уговорить супруга вернутся друзья.",
        "Девушка попросила: супруга остановится у ворот.",
        "Дед попросил внука. Остановится ли поезд?",
        "Дед попросил внука, остановится ли поезд.",
        "Мальчик попросил учителя вернутся.",
        "Гости попросили сторожа вернутся.",
        "Соседка спросила супруга вернётся ли сын.",
        "Они вернутся к ужину.",
        "Он вернётся домой, а она останется.",
        "Он учится утром и готовится к экзамену вечером.",
        "Я попросил его. Они вернутся к ужину.",
        "Я попросил его, и они вернутся к ужину.",
        "Те, кто просил его, вернутся к вечеру.",
        "Она велела детям: «Пусть они вернутся к ужину».",
        "Я спросил его, вернутся ли гости.",
        "Уговорить его вернутся родители.",
        "Я вижу, как он учится.",
        // Wrong government, a possible nominative or an inanimate object.
        "Я попросил ему вернутся.",
        "Я велел его вернутся.",
        "Я попросил они вернутся.",
        "Я попросил учителя вернутся.",
        "Она велела дочери вернутся.",
        "Я попросил книгу вернутся.",
        "Я встретил его вернутся.",
        // No single missing soft sign in this lemma.
        "Я попросил его останется.",
        "Я попросил её вернётся.",
        "Я попросил его позвонит.",
    ] {
        assert!(check(text, &[]).iter().all(|m| m.rule.id != ID), "{text}");
    }
}
