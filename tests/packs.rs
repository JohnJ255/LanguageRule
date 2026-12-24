use languagerule::{Lexicon, Packs, YoPolicy};
use std::{collections::HashSet, env, path::Path};

#[test]
fn directory_alone_adds_inflection_and_xml_without_english_fallback() {
    let path = Path::new("tests/packs");
    let packs = Packs::load(path, path, None, false).unwrap();
    let pack = packs.by_code("xx").unwrap();
    assert!(packs.by_locale("xx-US").is_none());
    assert_eq!(packs.by_locale("xx-XX").unwrap().locale, "xx-XX");
    assert_eq!(pack.lexicon.forms("lumoi").lemma.as_deref(), Some("lumo"));
    assert!(pack.lexicon.forms("lumo").forms.contains("lumoi"));
    let engine = pack.checker.as_ref().unwrap();
    let check = |s| engine.check(s, &HashSet::new(), &HashSet::new()).unwrap();
    let hits = check("🙂 dai lumo.");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].rule.id, "XX_NUMBER");
    assert_eq!(hits[0].offset, 7);
    assert_eq!(hits[0].replacements[0].value, "lumoi");
    assert!(check("dai lumoi. An test.").is_empty());
    assert!(Packs::load(path, path, Some("xx,zz"), false).is_err());
    let dict = Packs::load(path, path, None, true).unwrap();
    assert!(dict.by_code("xx").unwrap().checker.is_none());
}

#[test]
fn returned_forms_round_trip_in_their_actual_case() {
    let lex = Lexicon::from_tsv(
        "iLumo\tiLumo\tN:SG\niLumoi\tiLumo\tN:PL\niLumoa\tiLumo\tN:A\n\
         ilumoa\tother\tV:SG\niLumoe\tiLumo\tN:E\nilumoe\tiLumo\tN:E\n\
         ilumoi\tilumo\tN:PL\niLumos\tiLumo\tN:ALT\niLumos\tilumo\tN:ALT\n",
    )
    .unwrap();
    let result = lex.forms("iLumo");
    assert_eq!(result.status, "confirmed");
    assert_eq!(lex.forms("iLumos").status, "ambiguous");
    // One lowercase spelling has a distinct, case-sensitive lemma, one
    // belongs to a different family, and one is a verified equivalent.
    assert_eq!(
        result.forms.iter().map(String::as_str).collect::<Vec<_>>(),
        ["iLumoa", "iLumoi", "ilumoe"]
    );
    for word in result.forms {
        let readings = lex.analyze(&word);
        assert!(!readings.is_empty());
        assert!(readings
            .iter()
            .all(|r| r.lemma == "iLumo" && r.pos.starts_with("N:")));
    }
}

#[test]
fn forms_limit_counts_only_distinct_alternatives() {
    let mut tsv = String::from("lumo\tlumo\tN:SG\n");
    for i in 0..256 {
        let a = char::from(b'a' + (i / 26) as u8);
        let b = char::from(b'a' + (i % 26) as u8);
        tsv.push_str(&format!("lumo{a}{b}\tlumo\tN:PL\n"));
    }
    tsv.push_str("lumoaa\tlumo\tN:ALT\n");
    let result = Lexicon::from_tsv(&tsv).unwrap().forms("Lumo");
    assert_eq!(result.status, "confirmed");
    assert_eq!(result.forms.len(), 256);
    assert!(!result.forms.contains("lumo"));

    tsv.push_str("lumozz\tlumo\tN:PL\n");
    let result = Lexicon::from_tsv(&tsv).unwrap().forms("lumo");
    assert_eq!(result.status, "ambiguous");
    assert!(result.forms.is_empty() && result.lemma.is_none());
}

#[test]
fn optional_yo_never_licenses_arbitrary_dots_or_rewrites_homographs() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&root);
    let packs = Packs::load(root, &root.join("languages"), Some("ru"), false).unwrap();
    assert!(packs.by_code("en").is_none());
    let engine = packs.by_locale("ru-RU").unwrap().checker.as_ref().unwrap();
    let check = |text: &str, policy, disabled| {
        engine
            .check_with_yo(text, &disabled, &HashSet::new(), policy)
            .unwrap()
    };
    let sample = "🌲 Елка, ежик, БЕРЕЗА, шел.";
    let compound = check(
        "Вот красно‑желтая ткань.",
        YoPolicy::Consistent,
        HashSet::new(),
    );
    assert!(
        compound
            .iter()
            .any(|m| m.rule.id == "MissingYO" && m.replacements[0].value == "красно‑жёлтая"),
        "{compound:?}"
    );
    let strict = check(sample, YoPolicy::Consistent, HashSet::new());
    let changes: Vec<_> = strict
        .iter()
        .filter(|m| m.rule.id == "MissingYO")
        .map(|m| m.replacements[0].value.as_str())
        .collect();
    assert_eq!(changes, ["Ёлка", "ёжик", "БЕРЁЗА", "шёл"]);
    assert_eq!(
        strict
            .iter()
            .find(|m| m.rule.id == "MissingYO")
            .unwrap()
            .offset,
        3
    );
    for results in [
        check(sample, YoPolicy::Optional, HashSet::new()),
        check(sample, YoPolicy::Consistent, HashSet::from(["MissingYO"])),
        check(
            "Все, всё, мел, мёл, берег, берёг, сестры, сёстры.",
            YoPolicy::Consistent,
            HashSet::new(),
        ),
    ] {
        assert!(
            results.iter().all(|m| m.rule.id != "MissingYO"),
            "{results:?}"
        );
    }
    for (word, error) in [
        ("Витёк", false),
        ("Витьком", false),
        ("Витёка", true),
        ("Витёком", true),
        ("Бёрёза", true),
        ("Кёрова", true),
        ("Карёва", true),
        ("Тёмно-бордовая", false),
    ] {
        let hits = check(&format!("Вот {word}."), YoPolicy::Optional, HashSet::new());
        assert_eq!(
            hits.iter().any(|m| m.rule.id == "MORFOLOGIK_RULE_RU_RU"),
            error,
            "{word} {hits:?}"
        );
    }
}
