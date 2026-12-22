use languagerule::{tokenize, Packs};
use std::{env, path::Path};

#[test]
fn packs_choose_contextual_readings_and_group_only_agreeing_neighbours() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&root);
    let packs = Packs::load(root, &root.join("languages"), None, false).unwrap();
    let ru = &packs.by_code("ru").unwrap().lexicon;
    let ts = tokenize(ru, "Она пила воду. Острая пила. Из прочной стали.");
    assert!(ts[1].readings.iter().all(|r| r.lemma == "пить"));
    assert_eq!(ts[1].original_readings(), ru.analyze("пила"));
    assert!(ts[5].readings.iter().any(|r| r.lemma == "пила"));
    assert!(ts[9]
        .readings
        .iter()
        .all(|r| r.lemma == "сталь" && r.pos.ends_with(":R")));
    let ts = tokenize(ru, "Видна чёрная кошка. Очень старые каменные стены.");
    assert!(ts[1].readings.iter().all(|r| !r.pos.starts_with("NN:Fam:")));
    assert!(ts[1]
        .original_readings()
        .iter()
        .any(|r| r.pos.starts_with("NN:Fam:")));
    assert!(ts[1].chunks.contains(&"B-NP-singular"));
    assert!(ts[2].chunks.contains(&"E-NP-singular"));
    assert!(ts[5].chunks.contains(&"B-NP-plural"));
    assert!(ts[6].chunks.contains(&"I-NP-plural"));
    assert!(ts[7].chunks.contains(&"E-NP-plural"));
    for input in ["Старые кошка.", "Старые\n\nстены.", "Старые, стены."]
    {
        assert!(
            !tokenize(ru, input)[0]
                .chunks
                .iter()
                .any(|t| t.starts_with("B-NP")),
            "{input}"
        );
    }
    let en = &packs.by_code("en").unwrap().lexicon;
    for s in ["We may move.", "We may not move.", "We may not even move."] {
        let tokens = tokenize(en, s);
        let t = tokens.iter().find(|t| t.raw == "move").unwrap();
        assert!(
            t.original_readings().len() > 1 && t.readings.len() == 1 && t.readings[0].pos == "VB",
            "{s}: {t:?}"
        );
    }
    let ts = tokenize(en, "We had already left. My best friends left.");
    assert!(ts[2].chunks.contains(&"I-VP") && ts[3].chunks.contains(&"I-VP"));
    assert!(!ts[3].chunks.contains(&"B-VP"));
    assert!(ts[3].readings.iter().all(|r| r.pos == "VBN"));
    assert!(ts[6].readings.iter().all(|r| r.pos == "JJS"));
    assert!(ts[7].chunks.contains(&"E-NP-plural"));
    assert!(ts[8].readings.iter().any(|r| r.pos == "VBD"));
    assert!(ts[8].chunks.contains(&"B-VP"));
    let engine = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    for (s, word, pos) in [
        ("All you need bring are pencils.", "need", "MD"),
        (
            "If this is what you want please contact a lawyer.",
            "please",
            "RB",
        ),
    ] {
        let tokens = tokenize(en, s);
        let t = tokens.iter().find(|t| t.raw == word).unwrap();
        assert_eq!(t.readings.len(), 1, "{s}: {t:?}");
        assert_eq!(t.readings[0].pos, pos);
        let hits = engine
            .check(s, &Default::default(), &Default::default())
            .unwrap();
        assert!(
            !hits.iter().any(|m| matches!(
                m.rule.id.as_str(),
                "MISSING_TO_BEFORE_A_VERB" | "ATD_VERBS_TO_COLLOCATION" | "LR_FALLBACK_EN_CONTROL"
            )),
            "{s}: {hits:?}"
        );
    }
}
