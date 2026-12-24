use languagerule::{Packs, YoPolicy};
use std::{collections::HashSet, path::Path};

#[test]
fn explicit_dots_need_independent_evidence_in_every_policy() {
    let data = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), Some("ru"), false).unwrap();
    let engine = packs.by_code("ru").unwrap().checker.as_ref().unwrap();
    let prefix = "🙂 Слово ";
    let spelling = "MORFOLOGIK_RULE_RU_RU";
    for (policy, disabled) in [
        (YoPolicy::Optional, HashSet::new()),
        (YoPolicy::Consistent, HashSet::new()),
        (YoPolicy::Consistent, HashSet::from(["MissingYO"])),
    ] {
        let check = |word: &str| {
            engine
                .check_with_yo(
                    &format!("{prefix}{word}."),
                    &disabled,
                    &HashSet::new(),
                    policy,
                )
                .unwrap()
                .into_iter()
                .filter(|m| m.rule.id == spelling || m.rule.id == "MissingYO")
                .collect::<Vec<_>>()
        };
        for word in [
            "Ерёма",
            "Ерёмы",
            "Ерёме",
            "Ерёму",
            "Ерёмой",
            "Ерёмою",
            "ЕРЁМАМИ",
            "Дёму",
            "Сёме",
            "Васёну",
            "ВАСЁНОЙ",
            "взлётно-посадочными",
            "взлётно-посадочной",
            "взлётно-посадочных",
            "Приёмно-передающие",
            "РАСЧЁТНО-КАССОВЫЙ",
            "подъёмно‑транспортные",
            "Учётно‐отчётный",
            "учётно-отчётных",
            "чьё-либо",
            "Чьё‑нибудь",
            "ЧЬЁ-ЛИБО",
            // A permitted dotted stem does not force other readings to change.
            "Ерему",
            "Сему",
            "берег",
            "берёг",
            "все",
            "всё",
            "мел",
            "мёл",
        ] {
            let hits = check(word);
            assert!(hits.is_empty(), "{policy:?} {word}: {hits:?}");
        }
        for word in ["учётно-отчетных", "учетно-отчётных"] {
            let hits = check(word);
            assert!(
                hits.iter().all(|m| m.rule.id != spelling),
                "{policy:?} {word}: {hits:?}"
            );
        }
        for word in [
            // Wrong vowel or ending, missing stem evidence, invalid case.
            "Ёрема",
            "Еремё",
            "Ерёмё",
            "Пётруша",
            "Пётра",
            "Пётя",
            "Карёва",
            "Витёка",
            "ерёму",
            "ЕрЁму",
            "Бёрёза",
            "Вёзде",
            // A real compound with a misplaced dot; a made-up pairing;
            // and still-invalid inflections of otherwise proven stems.
            "воённо-морской",
            "расчётно-кассовыё",
            "взлетно-посадочныё",
            "взлётно-кассовый",
            "учётно-отчетнх",
            "взлЁтно-посадочной",
            "чьё-нибуть",
            "чьё-либё",
            "чёё-либо",
        ] {
            let hits = check(word);
            assert_eq!(hits.len(), 1, "{policy:?} {word}: {hits:?}");
            let hit = &hits[0];
            assert_eq!(hit.rule.id, spelling, "{policy:?} {word}: {hits:?}");
            assert_eq!(
                (hit.offset, hit.length),
                (prefix.encode_utf16().count(), word.encode_utf16().count())
            );
        }
        let hits = check("береза");
        if policy == YoPolicy::Consistent && disabled.is_empty() {
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].rule.id, "MissingYO");
            assert_eq!(hits[0].replacements[0].value, "берёза");
        } else {
            assert!(hits.is_empty(), "{hits:?}");
        }
    }
}
