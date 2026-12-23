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
