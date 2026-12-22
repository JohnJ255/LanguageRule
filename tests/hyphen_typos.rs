use languagerule::{Checker, Language, Lexicon};
use std::{collections::HashSet, path::Path, sync::Arc};

#[test]
fn single_component_repairs_preserve_the_other_half_and_require_licensed_compounds() {
    let data = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    for lang in [Language::English, Language::Russian] {
        let checker = Checker::load(root, Arc::new(Lexicon::load(root, lang).unwrap())).unwrap();
        let id = if lang == Language::English {
            "MORFOLOGIK_RULE_EN_US"
        } else {
            "MORFOLOGIK_RULE_RU_RU"
        };
        let pairs: &[(&str, &str, &str)] = if lang == Language::English {
            &[
                ("water-savign", "water-saving", " showerhead"),
                ("moss-coverred", "moss-covered", " doorframes"),
                ("hand-paitned", "hand-painted", " washcloths"),
                ("hand-paitned", "hand-painted", " sign"),
                ("moss-coverred", "moss-covered", " wall"),
                ("watre-saving", "water-saving", " device"),
                ("raain-soaked", "rain-soaked", " garden"),
                ("Glass‑coatde", "Glass‑coated", " panel"),
                ("well-wron", "well-worn", " path"),
            ]
        } else {
            &[
                ("русско-испанкский", "русско-испанский", " словарь"),
                ("англо‑испанксого", "англо‑испанского", " словаря"),
                ("руссок-испанский", "русско-испанский", " словарь"),
                ("челвоек-вампир", "человек-вампир", ""),
                ("человкеу-вампиру", "человеку-вампиру", ""),
                ("Челвоек‐вампир", "Человек‐вампир", ""),
                ("человек‑вампирр", "человек‑вампир", ""),
                ("краасно-жёлтый", "красно-жёлтый", ""),
                ("Санкт-Петербрга", "Санкт-Петербурга", ""),
                ("Сантк-Петербург", "Санкт-Петербург", ""),
            ]
        };
        let prefix = if lang == Language::English {
            "🙂 The "
        } else {
            "🙂 Вот "
        };
        for &(bad, good, suffix) in pairs {
            let text = format!("{prefix}{bad}{suffix}.");
            let hits = checker
                .check(&text, &HashSet::new(), &HashSet::new())
                .unwrap();
            let issue = hits
                .iter()
                .find(|m| m.rule.id == id)
                .unwrap_or_else(|| panic!("{text}: {hits:?}"));
            let choices: Vec<_> = issue
                .replacements
                .iter()
                .map(|r| r.value.as_str())
                .collect();
            assert_eq!(choices.first(), Some(&good), "{text}: {hits:?}");
            assert_eq!(issue.offset, prefix.encode_utf16().count());
            assert_eq!(issue.length, bad.encode_utf16().count());
            assert_eq!(choices.len(), choices.iter().collect::<HashSet<_>>().len());
            assert!(choices.len() <= 20);
            let clean = format!("{prefix}{good}{suffix}.");
            let hits = checker
                .check(&clean, &HashSet::new(), &HashSet::new())
                .unwrap();
            assert!(hits.iter().all(|m| m.rule.id != id), "{clean}: {hits:?}");
        }
        let (bad, _, suffix) = pairs[0];
        let text = format!("{prefix}{bad}{suffix}.");
        for (skip, personal) in [
            (HashSet::from([id]), HashSet::new()),
            (HashSet::new(), HashSet::from([bad.to_string()])),
        ] {
            let hits = checker.check(&text, &skip, &personal).unwrap();
            assert!(hits.iter().all(|m| m.rule.id != id), "{text}: {hits:?}");
        }
        if lang == Language::English {
            // The same cached surface occurs with and without a nominal head.
            for (text, expected) in [
                (
                    "Try hand-paitned. The hand-paitned sign fell.",
                    [false, true],
                ),
                (
                    "The hand-paitned sign fell. Try hand-paitned.",
                    [true, false],
                ),
            ] {
                let hits = checker
                    .check(text, &HashSet::new(), &HashSet::new())
                    .unwrap();
                let fixed: Vec<_> = hits
                    .iter()
                    .filter(|m| m.rule.id == id)
                    .map(|m| m.replacements.iter().any(|r| r.value == "hand-painted"))
                    .collect();
                assert_eq!(fixed, expected, "{text}: {hits:?}");
            }
            for (text, invalid) in [
                ("The copeer-bucket lid broke.", "copper-bucket"),
                ("A swifttly-painted wall.", "swiftly-painted"),
                ("The wall was hand-paitned. Signs appeared.", "hand-painted"),
                ("An unknown hannd-paitned word.", "hand-painted"),
            ] {
                let hits = checker
                    .check(text, &HashSet::new(), &HashSet::new())
                    .unwrap();
                assert!(
                    hits.iter()
                        .all(|m| m.replacements.iter().all(|r| r.value != invalid)),
                    "{text}: {hits:?}"
                );
            }
        }
    }
}
