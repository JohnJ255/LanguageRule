use languagerule::{tokenize, Packs};
use std::{env, path::Path};

#[test]
fn auxiliary_complements_and_appositions_require_separate_predicates() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), Some("en"), false).unwrap();
    let checker = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    let ids = |text: &str| {
        checker
            .check(text, &Default::default(), &Default::default())
            .unwrap()
            .into_iter()
            .map(|m| m.rule.id)
            .collect::<Vec<_>>()
    };
    for text in [
        "Let's not lose our books.",
        "Let’s not break the rules.",
        "Let's each take a turn.",
        "Why don't men work here?",
        "Why don’t men help their neighbors?",
        "Do all plants require water?",
        "Do these still have gas?",
        "Isn’t it the lamp you wanted?",
        "Aren’t you my doctor?",
        "Wasn't it my book?",
        "We parents sometimes become upset.",
        "We wives have to wait.",
        "We parents often help children.",
        "He has experience that may be helpful.",
        "They have work that they must finish.",
        "I have books that she enjoys.",
    ] {
        assert_eq!(ids(text), Vec::<String>::new(), "{text}");
    }
    for (text, id) in [
        ("We likes to wait.", "BASE_FORM"),
        ("You drives slowly.", "BASE_FORM"),
        ("I have make that decision.", "PRP_HAVE_VB"),
        ("He has write that sentence.", "PRP_HAVE_VB"),
        ("Let's eats lunch.", "LETS_LET"),
        ("I don't men you.", "MEAN_MAN"),
    ] {
        assert!(ids(text).iter().any(|s| s == id), "{text}");
    }
    for text in ["Let's not wait.", "Let’s just leave."] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(ts[1].readings.iter().any(|r| r.pos == "PRP_O1P"));
        assert!(ts[1].original_readings().iter().any(|r| r.lemma == "have"));
        assert_eq!(&text[ts[1].start..ts[1].end], ts[1].raw);
    }
    for text in [
        "We parents\n\noften help children.",
        "We parents often\n\nhelp children.",
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(ts[1].readings.iter().any(|r| r.pos == "VBZ"), "{text}");
    }
    for (text, count, alerts) in [
        ("We drove at 40 m.p.h. on the road.", 1, 0),
        ("We drove at ten m.p.h. on the road.", 1, 0),
        ("It ran at 300 r.p.m. and then stopped.", 1, 0),
        ("She drove at 35 m.p.h. It was cold.", 2, 0),
        ("The limit is 50 k.p.h. drivers should know.", 2, 1),
        ("The limit is 50 k.p.h.\n\non this road.", 2, 1),
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert_eq!(ts.iter().filter(|t| t.first).count(), count, "{text}");
        assert_eq!(
            ids(text)
                .iter()
                .filter(|s| *s == "UPPERCASE_SENTENCE_START")
                .count(),
            alerts,
            "{text}"
        );
    }
}
