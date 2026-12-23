use languagerule::{tokenize, Packs};
use std::{env, path::Path};

#[test]
fn english_patterns_respect_local_roles_without_swallowing_real_errors() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), Some("en"), false).unwrap();
    let checker = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    let check = |text: &str| {
        checker
            .check(text, &Default::default(), &Default::default())
            .unwrap()
    };
    for text in [
        "They all work here.",
        "They all met outside.",
        "We all need help.",
        "Mother’s Day is in May.",
        "Do you like Valentine’s Day?",
        "Do you like Valentine's Day?",
        "Building A opened last month.",
        "Team A owns a nice car.",
        "Part A is in print.",
        "Several candidates prefer option A over option B.",
        "A criteria list is ready.",
        "I have a feeling small birds will hide.",
        "The .485 update was ready.",
    ] {
        let matches = check(text);
        assert!(matches.is_empty(), "{text}: {matches:?}");
    }
    for (text, id) in [
        (
            "The chances they had went to another team.",
            "HAVE_PART_AGREEMENT",
        ),
        (
            "The resources the company had were scarce.",
            "HAVE_PART_AGREEMENT",
        ),
        ("It's only leaves and flowers.", "IS_VBZ"),
    ] {
        let matches = check(text);
        assert!(
            !matches.iter().any(|m| m.rule.id == id),
            "{text}: {matches:?}"
        );
    }
    let question = check("Are NASA research projects in trouble?");
    assert!(
        !question
            .iter()
            .any(|m| matches!(m.rule.id.as_str(), "WH_AUX_PROPER_NOUN_AGR" | "HE_VERB_AGR")),
        "{question:?}"
    );
    for (text, rule, old, new) in [
        (
            "There are many group that we like.",
            "THERE_RE_MANY",
            "group",
            "groups",
        ),
        (
            "There are several book that we need.",
            "THERE_RE_MANY",
            "book",
            "books",
        ),
        (
            "They all played good.",
            "EVERYTHING_WENT_GOOD",
            "good",
            "well",
        ),
        (
            "I thought that he had went to school.",
            "HAVE_PART_AGREEMENT",
            "went",
            "gone",
        ),
        (
            "I know that she has went to school.",
            "HAVE_PART_AGREEMENT",
            "went",
            "gone",
        ),
        (
            "They had went to London.",
            "HAVE_PART_AGREEMENT",
            "went",
            "gone",
        ),
        (
            "I must have wrote a letter.",
            "HAVE_PART_AGREEMENT",
            "wrote",
            "written",
        ),
        (
            "Have Sarah bought the tickets?",
            "WH_AUX_PROPER_NOUN_AGR",
            "Have",
            "Has",
        ),
        (
            "It is looks like a bird.",
            "IS_VBZ",
            "is looks",
            "is looking",
        ),
        ("We need a orange.", "EN_A_VS_AN", "a", "an"),
        ("This is a sports.", "A_NNS", "a sports", "a sport"),
        (
            "Several student attended.",
            "MANY_NN",
            "Several student",
            "Several students",
        ),
        ("A apple rolled.", "EN_A_VS_AN", "A", "An"),
        (
            "The company a economist joined has moved.",
            "EN_A_VS_AN",
            "a",
            "an",
        ),
        (
            "Do you like Valentine’s day?",
            "CAPITALIZATION",
            "Valentine’s day",
            "Valentine’s Day",
        ),
        (
            "Their mother's day cards look nice.",
            "CAPITALIZATION",
            "mother's day",
            "Mother's Day",
        ),
    ] {
        let alerts = check(text);
        let hit = alerts
            .iter()
            .find(|m| m.rule.id == rule)
            .unwrap_or_else(|| panic!("{text}: {alerts:?}"));
        let pos = text
            .match_indices(old)
            .find(|(at, _)| *at == 0 || text[..*at].ends_with(' '))
            .unwrap()
            .0;
        let start = text[..pos].encode_utf16().count();
        assert_eq!(
            (hit.offset, hit.length),
            (start, old.encode_utf16().count()),
            "{text}"
        );
        assert_eq!(hit.replacements[0].value, new, "{text}");
    }
    for (text, i) in [("They all met.", 1), ("They all work here.", 1)] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(ts[i].original_readings().iter().any(|r| r.pos == "NN:U"));
        assert!(!ts[i].readings.iter().any(|r| r.pos.starts_with("NN")));
        assert!(ts[i].readings.iter().any(|r| r.pos == "PRP"));
        assert!(ts[i].chunks.iter().any(|c| c.starts_with("E-NP")));
    }
    for text in [
        "The .485 update was ready.",
        "We bought a .25 liter bottle.",
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert_eq!(ts.iter().filter(|t| t.first).count(), 1);
        let decimal = ts
            .iter()
            .find(|t| t.raw.starts_with('.') && t.raw.len() > 1)
            .unwrap();
        assert_eq!(&text[decimal.start..decimal.end], decimal.raw);
        assert_eq!(decimal.readings[0].pos, "CD");
    }
    for text in ["Many claim that we knew.", "Few report that they saw him."] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(
            ts[1].readings.iter().all(|r| r.pos == "VBP"),
            "{text}: {ts:?}"
        );
    }
    for text in [
        "Nine millimeter bullet is new.",
        "Six meter cable is ready.",
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(ts[2].chunks.contains(&"E-NP-singular"), "{text}: {ts:?}");
    }
}
