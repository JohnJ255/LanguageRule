use languagerule::Packs;
use std::{collections::HashSet, env, path::Path};

#[test]
fn contextual_heads_recover_the_lexical_lemma_without_masking_agreement_errors() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), Some("en"), false).unwrap();
    let checker = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    for (text, word, pos, lemma, unwanted) in [
        (
            "This leaves open a different question.",
            "leaves",
            "VBZ",
            "leave",
            "THIS_NNS_VB",
        ),
        (
            "She knows how this works.",
            "works",
            "VBZ",
            "work",
            "THIS_NNS_VB",
        ),
        (
            "This stops running after lunch.",
            "stops",
            "VBZ",
            "stop",
            "THIS_NNS_VB",
        ),
        (
            "They have seen those lights before.",
            "lights",
            "NNS",
            "light",
            "THIS_NNS",
        ),
        (
            "Please check your credit report to find the problem.",
            "report",
            "NN:UN",
            "report",
            "ADMIT_ENJOY_VB",
        ),
        (
            "I suggested to Bill that she wait.",
            "Bill",
            "NNP",
            "Bill",
            "ADMIT_ENJOY_VB",
        ),
    ] {
        let ts = languagerule::tokenize(&checker.lexicon, text);
        let head = ts.iter().find(|t| t.raw == word).unwrap();
        assert!(
            head.readings
                .iter()
                .any(|r| r.pos == pos && r.lemma == lemma),
            "{text}: {head:?}"
        );
        assert!(head.original_readings().len() > 1, "{text}: {head:?}");
        let hits = checker
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap();
        assert!(
            !hits.iter().any(|m| m.rule.id == unwanted),
            "{text}: {hits:?}"
        );
    }
    for (text, expected) in [
        ("This pictures are old.", "THIS_NNS_VB"),
        ("This deals include free shipping.", "THIS_NNS_VB"),
        ("I enjoy to swim.", "ADMIT_ENJOY_VB"),
    ] {
        let hits = checker
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap();
        assert!(
            hits.iter().any(|m| m.rule.id == expected),
            "{text}: {hits:?}"
        );
    }
}
