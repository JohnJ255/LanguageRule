use languagerule::{tokenize, Packs};
use std::{env, path::Path};

#[test]
fn an_indefinite_article_agrees_with_its_own_head_not_the_owner_or_next_subject() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), Some("en"), false).unwrap();
    let checker = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    let flagged = |text: &str| {
        checker
            .check(text, &Default::default(), &Default::default())
            .unwrap()
            .iter()
            .any(|m| m.rule.id == "A_NNS")
    };
    for (text, owner, head) in [
        ("We need a students' rights bill.", "students", "bill"),
        ("A new local workers’ union opened.", "workers", "union"),
        ("I ordered a new local farmers' guide.", "farmers", "guide"),
    ] {
        let ts = tokenize(&checker.lexicon, text);
        let pos = ts.iter().position(|t| t.raw == owner).unwrap();
        assert!(ts[pos].chunks.contains(&"I-NP-singular"), "{ts:?}");
        assert!(ts[pos].readings.iter().any(|r| r.pos == "NNS"));
        assert_eq!(ts[pos].end, ts[pos + 1].start);
        assert!(ts
            .iter()
            .any(|t| t.raw == head && t.chunks.contains(&"E-NP-singular")));
        assert!(!flagged(text), "{text}");
    }
    for text in [
        "In a busy city teachers carry chalk.",
        "In an ideal world researchers work together.",
        "In a quiet city teachers write manuals.",
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(ts[3].chunks.contains(&"E-NP-singular"), "{ts:?}");
        assert!(ts[3].original_readings().iter().any(|r| r.pos == "JJ"));
        assert!(!ts[3].readings.iter().any(|r| r.pos == "JJ"));
        assert!(ts[4].chunks.contains(&"B-NP-plural"), "{ts:?}");
        assert!(ts[5].chunks.contains(&"B-VP"), "{ts:?}");
        assert!(!flagged(text), "{text}");
    }
    for text in [
        "We need a students.",
        "We need a students'.",
        "We need a students ’ meeting.",
        "We ordered a wooden chairs.",
    ] {
        assert!(flagged(text), "{text}");
    }
    for text in [
        "In a busy city teachers.",
        "In a busy city\n\nteachers carry chalk.",
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(ts[3].readings.iter().any(|r| r.pos == "JJ"), "{ts:?}");
    }
}

#[test]
fn a_distinct_nominal_head_is_required_before_grouping_ambiguous_modifiers() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), Some("en"), false).unwrap();
    let checker = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    let flagged = |text: &str, id: &str| {
        checker
            .check(text, &Default::default(), &Default::default())
            .unwrap()
            .iter()
            .any(|m| m.rule.id == id)
    };
    for (text, head) in [
        (
            "We remembered its unusually lively soundtrack.",
            "soundtrack",
        ),
        (
            "With its otherwise quiet engine, the car was popular.",
            "engine",
        ),
        (
            "After its very carefully organized and successful exhibition, the gallery closed.",
            "exhibition",
        ),
        (
            "We learned of its carefully managed and highly valued program.",
            "program",
        ),
        ("We talked about its functioning later.", "functioning"),
        (
            "We heard about its not entirely reliable equipment.",
            "equipment",
        ),
        (
            "I remember the studio and its not working equipment.",
            "equipment",
        ),
        (
            "The engine and its surviving components were sold.",
            "components",
        ),
        ("Its first ever public concert was a success.", "concert"),
    ] {
        let ts = tokenize(&checker.lexicon, text);
        let i = ts.iter().position(|t| t.lower == "its").unwrap();
        let j = ts.iter().position(|t| t.raw == head).unwrap();
        assert!(
            ts[i].chunks.iter().any(|tag| tag.starts_with("B-NP-")),
            "{text}: {ts:?}"
        );
        assert!(
            ts[i + 1..j]
                .iter()
                .all(|t| t.chunks.iter().any(|tag| tag.starts_with("I-NP-"))),
            "{text}: {ts:?}"
        );
        assert!(
            ts[j].chunks.iter().any(|tag| tag.starts_with("E-NP-")),
            "{text}: {ts:?}"
        );
        for id in ["IT_IS", "ITS_TO_IT_S"] {
            assert!(!flagged(text, id), "{text}: {id}");
        }
    }
    for text in [
        "The roofs of apartment blocks often leak.",
        "The pilots of transport planes flew west.",
        "The prices of government bonds fell.",
        "The outlines of sailing ships",
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(ts[4].original_readings().iter().any(|r| r.pos == "VBZ"));
        assert!(ts[4].readings.iter().any(|r| r.pos == "NNS"));
        assert!(!ts[4].readings.iter().any(|r| r.pos == "VBZ"));
        assert!(!flagged(text, "AGREEMENT_SENT_START"), "{text}");
    }
    for text in [
        "Many fruit and vegetable stands opened.",
        "Many plastic, paper and glass cups filled the bin.",
        "A few trade and non-trade barriers remain.",
        "Several IT projects are ready.",
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(
            ts.iter()
                .any(|t| matches!(t.lower.as_str(), "few" | "many" | "several")
                    && t.chunks.contains(&"B-NP-plural")),
            "{ts:?}"
        );
        for id in ["MANY_NN", "MANY_NN_U"] {
            assert!(!flagged(text, id), "{text}: {id}");
        }
    }
    for (text, id) in [
        ("I think its just not fair.", "IT_IS_2"),
        ("She tried again and its not working today.", "IT_IS_2"),
        ("She tried again and its not working anymore.", "IT_IS"),
        ("They told me its not entirely reliable.", "IT_IS"),
        ("I think its very often cloudy.", "ITS_TO_IT_S"),
        ("Its raining again.", "ITS_TO_IT_S"),
        ("There are many bottle.", "MANY_NN"),
        (
            "The windows of glass breaks easily.",
            "AGREEMENT_SENT_START",
        ),
    ] {
        assert!(flagged(text, id), "{text}: {id}");
    }
    for text in [
        "The roofs of metal blocks wind.",
        "The roofs of metal blocks\n\noften leak.",
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(
            ts[4].readings.iter().any(|r| r.pos == "VBZ"),
            "{text}: {ts:?}"
        );
    }
    for text in [
        "Its nearly dark outside.",
        "Its raining again.",
        "Its carefully guarded\n\nsecrets vanished.",
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(
            !ts[0].chunks.iter().any(|tag| tag.starts_with("B-NP-")),
            "{text}: {ts:?}"
        );
    }
    // "well" can itself be a noun; in either reading, a paragraph
    // boundary must prevent "kept" attaching to the following head.
    let ts = tokenize(&checker.lexicon, "Its well kept\n\nsecrets vanished.");
    assert!(ts[2].chunks.contains(&"B-VP"), "{ts:?}");
    assert!(ts[3].first);
}
