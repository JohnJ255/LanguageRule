//! A scoped correction takes precedence over a general warning about two negatives.
use languagerule::Packs;
use std::{collections::HashSet, env, path::Path};

#[test]
fn emphatic_negation_changes_only_the_first_particle() {
    const ID: &str = "LR_RU_NEVER_ONCE";
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let path = Path::new(&root);
    let packs = Packs::load(path, &path.join("languages"), Some("ru"), false).unwrap();
    let ru = packs.by_code("ru").unwrap().checker.as_ref().unwrap();
    let check = |text: &str, disabled: &[&str]| {
        ru.check(text, &disabled.iter().copied().collect(), &HashSet::new())
            .unwrap()
    };
    for (prefix, bad, following, good) in [
        ("Они ", "не", " разу не бывали в горах.", "ни"),
        ("", "Не", " разу я не слышал такого шума!", "Ни"),
        ("🙂 Мы ", "не", " разу ещё не встречались.", "ни"),
        ("Она ", "не", " разу не открывала окно.", "ни"),
    ] {
        let text = format!("{prefix}{bad}{following}");
        let hits = check(&text, &[]);
        let issue = hits
            .iter()
            .find(|m| m.rule.id == ID)
            .unwrap_or_else(|| panic!("{text}: {hits:?}"));
        assert_eq!(
            (issue.offset, issue.length),
            (prefix.encode_utf16().count(), bad.encode_utf16().count())
        );
        assert_eq!(issue.replacements[0].value, good);
        assert!(!hits.iter().any(|m| m.rule.id == "DoubleNOT"));
        let clean = format!("{prefix}{good}{following}");
        assert!(
            check(&clean, &[])
                .iter()
                .all(|m| !matches!(m.rule.id.as_str(), ID | "DoubleNOT")),
            "{clean}"
        );
        assert!(check(&text, &["DoubleNOT"]).iter().any(|m| m.rule.id == ID));
        assert!(check(&text, &[ID]).iter().all(|m| m.rule.id != ID));
    }
    let fallback = check("Она не разу не открывала окно.", &[ID]);
    assert!(
        fallback.iter().any(|m| m.rule.id == "DoubleNOT"),
        "{fallback:?}"
    );
    for text in [
        "Я не раз гулял здесь.",
        "Она не раз не успевала к ужину.",
        "Не могу не улыбнуться.",
        "Я ещё ни разу не играл в шахматы.",
        "Она не взяла зонт и не надела плащ.",
        "Она ошиблась не раз. Не было времени.",
        "От раза к разу всё труднее было не смеяться.",
        "Он сказал «не разу», но я не расслышал.",
    ] {
        assert!(check(text, &[]).iter().all(|m| m.rule.id != ID), "{text}");
    }
}
