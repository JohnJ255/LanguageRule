use languagerule::{tokenize, Language, Lexicon, Packs};
use std::{env, path::Path};

#[test]
fn english_quantifiers_and_complements_respect_closed_groups_and_boundaries() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    for text in ["They all worked quietly.", "Clara all ready has finished."] {
        let tokens = tokenize(&lex, text);
        for t in &tokens[..2] {
            assert!(
                t.chunks.iter().any(|c| c.starts_with("E-NP")),
                "{text}: {tokens:?}"
            );
        }
    }
    for (text, head) in [
        ("All fresh apples fell.", 2),
        ("The three major coastal towns grew.", 4),
        ("The 7 narrow bridges collapsed.", 3),
    ] {
        let tokens = tokenize(&lex, text);
        assert!(
            tokens[0].chunks.contains(&"B-NP-plural"),
            "{text}: {tokens:?}"
        );
        assert!(
            tokens[head].chunks.contains(&"E-NP-plural"),
            "{text}: {tokens:?}"
        );
        assert!(tokens[1..head]
            .iter()
            .all(|t| !t.chunks.iter().any(|c| c.starts_with("E-NP"))));
    }
    let tokens = tokenize(&lex, "The two.\n\nOther towns grew.");
    assert!(!tokens[0].chunks.contains(&"B-NP-plural"));
    for (text, pos) in [("We kept it clean.", "JJ"), ("We sent you books.", "NNS")] {
        let tokens = tokenize(&lex, text);
        assert!(
            tokens[3].readings.iter().any(|r| r.pos == pos),
            "{text}: {tokens:?}"
        );
    }
    let tokens = tokenize(&lex, "She knows it works.");
    assert!(tokens[3].readings.iter().all(|r| r.pos == "VBZ"));
    let tokens = tokenize(&lex, "They didn't call us.");
    assert!(tokens[3].chunks.contains(&"B-VP"), "{tokens:?}");
    let tokens = tokenize(&lex, "Each wheel turns slowly.");
    assert!(tokens[2].chunks.contains(&"B-VP"), "{tokens:?}");
    for preposition in ["for", "with"] {
        let text = format!("We paid {preposition} each delivery boxes.");
        let tokens = tokenize(&lex, &text);
        let head = &tokens[5];
        assert!(head.readings.iter().any(|r| r.pos == "VBZ"));
        assert!(head.readings.iter().any(|r| r.pos == "NNS"));
        assert!(!head.chunks.contains(&"B-VP"), "{tokens:?}");
    }
    let tokens = tokenize(&lex, "The wheel turns.");
    assert!(tokens[2].readings.iter().any(|r| r.pos == "VBZ"));
    let tokens = tokenize(&lex, "Her painting in June.");
    assert!(tokens[1].chunks.contains(&"E-NP-singular"), "{tokens:?}");
    for (text, count) in [
        ("See Fig. 6 for the route.", 1),
        ("We bought a 12 oz. bottle.", 1),
        ("He drew a fig. I watched.", 2),
        ("See Fig.\n\n6 is missing.", 2),
    ] {
        assert_eq!(
            tokenize(&lex, text).iter().filter(|t| t.last).count(),
            count,
            "{text}"
        );
    }
}

#[test]
fn english_compounds_and_predicates_keep_their_boundaries_without_pack_rules() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    let text = "🙂 A 9-mile ride took a 1.25-hour slot. A 64-MB card was enough.";
    let ts = tokenize(&lex, text);
    for form in ["9-mile", "25-hour", "64-MB"] {
        let token = ts.iter().find(|t| t.raw == form).unwrap();
        assert_eq!(&text[token.start..token.end], form);
        assert!(token.readings.is_empty(), "{token:?}");
    }
    assert_eq!(ts.iter().filter(|t| t.last).count(), 2);
    for (text, separate) in [
        ("We need a 9-miel route.", "miel"),
        ("The count is 9 - miles.", "miles"),
        ("A 6-pages report.", "pages"),
        ("Size: 8-16-MB.", "MB"),
        ("Version 2.4.7-GB.", "GB"),
    ] {
        assert!(
            tokenize(&lex, text).iter().any(|t| t.raw == separate),
            "{text}"
        );
    }
    for (text, owner) in [
        ("Route 23's last stop.", "23"),
        ("Unit ZX-8’s door.", "ZX-8"),
    ] {
        let tokens = tokenize(&lex, text);
        let suffix = &tokens[2];
        assert_eq!(tokens[1].raw, owner);
        assert_eq!(tokens[1].end, suffix.start);
        assert_eq!(suffix.lower, "'s");
        assert!(suffix.readings.iter().any(|r| r.pos == "POS"));
    }
    let ts = tokenize(&lex, "The dusk-painted windows rattled.");
    assert!(ts[0].chunks.contains(&"B-NP-plural"));
    assert!(ts[1].chunks.contains(&"I-NP-plural"));
    assert!(ts[1].readings.is_empty());
    assert!(ts[2].chunks.contains(&"E-NP-plural"));
    for text in [
        "The dusk-painted, windows rattled.",
        "The dusk-painted\n\nwindows rattled.",
        "The dusk-PAINTED windows rattled.",
    ] {
        assert!(
            !tokenize(&lex, text)[1].chunks.contains(&"I-NP-plural"),
            "{text}"
        );
    }

    for text in ["The birds will sing.", "The kids want to skate."] {
        let ts = tokenize(&lex, text);
        assert!(ts[1].chunks.contains(&"E-NP-plural"), "{text}: {ts:?}");
        assert!(ts[2].chunks.contains(&"B-VP"), "{text}: {ts:?}");
        for token in &ts[3..ts.len() - 1] {
            assert!(token.chunks.contains(&"I-VP"), "{text}: {token:?}");
        }
    }
    let ts = tokenize(&lex, "A can of soup stood on a shelf.");
    assert!(ts[1].chunks.contains(&"E-NP-singular"));
    for text in [
        "The guides can show the paintings.",
        "The clerks will file the letter.",
    ] {
        let ts = tokenize(&lex, text);
        assert!(ts[2].chunks.contains(&"B-VP"), "{text}: {ts:?}");
        assert!(
            ts[3].chunks.contains(&"I-VP") && ts[3].chunks.contains(&"B-VP"),
            "{text}: {ts:?}"
        );
    }
    let ts = tokenize(&lex, "A sound plan to restore the harbour was ready.");
    assert!(ts[2].chunks.contains(&"E-NP-singular"));
    let ts = tokenize(&lex, "Notes in chapter 17 explain the diagram.");
    assert!(!ts[2].chunks.contains(&"B-VP"));
    let ts = tokenize(&lex, "We went to Rose's studio.");
    assert!(ts[2].chunks.contains(&"B-PP"));
    assert!(ts[3].readings.iter().any(|r| r.pos == "NNP"));
    assert!(ts[3].readings.iter().all(|r| !r.pos.starts_with("VB")));
}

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
