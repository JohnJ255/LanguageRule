use languagerule::{try_tokenize, Packs};
use std::{env, path::Path};

#[test]
fn lexical_noun_is_not_the_only_reading_in_names_identifiers_or_parallel_predicates() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), Some("en"), false).unwrap();
    let checker = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    let flagged = |text: &str| {
        checker
            .check(text, &Default::default(), &Default::default())
            .unwrap()
            .iter()
            .any(|m| m.rule.id == "TAT")
    };
    for text in [
        "We met Tat Green on the train.",
        "Our guests include Tom, Tat, Leo and Max.",
        "They knit and tat beautifully.",
        "Write to @user.tat, please.",
        "Open team.tat.notes now.",
    ] {
        assert!(!flagged(text), "{text}");
    }
    for text in [
        "She believes tat we are ready.",
        "Tat was unexpected.",
        "Is tat right?",
    ] {
        assert!(flagged(text), "{text}");
    }
    for (text, expected) in [
        ("We arranged an 8:30 a.m. meeting.", false),
        ("They attended an 8 p.m. class.", false),
        ("We arrived on 8:30 a.m.", true),
    ] {
        let matches = checker
            .check(text, &Default::default(), &Default::default())
            .unwrap();
        assert_eq!(
            matches.iter().any(|m| m.rule.id == "AT_TIME"),
            expected,
            "{text}"
        );
    }
    for (text, count) in [
        ("Use @user.alias here.", 1),
        ("Check main.view.name again. Done.", 2),
        ("He left.She stayed.", 2),
        ("Use a ruler. Start again.", 2),
        ("Keep it.clean today.", 2),
        ("We finish at 7 a.m. on Fridays.", 1),
        ("Leave at 11:30 p.m. every Tuesday.", 1),
        ("We arranged an 8:30 a.m. meeting.", 1),
        ("They attended an 8 p.m. class.", 1),
        ("Our 9 a.m. train was late.", 1),
        ("We arrived at 9 p.m. She stayed.", 2),
        ("We arrived at 9 p.m. people cheered.", 2),
        ("The answer is a. more follows.", 2),
    ] {
        let tokens = try_tokenize(&checker.lexicon, text).unwrap();
        assert_eq!(tokens.iter().filter(|t| t.first).count(), count, "{text}");
        for token in tokens {
            assert_eq!(&text[token.start..token.end], token.raw);
        }
    }
    let ts = try_tokenize(&checker.lexicon, "We invited Tat Young for tea.").unwrap();
    assert!(ts[2].original_readings().iter().any(|r| r.pos == "NN:U"));
    assert!(ts[2].readings.iter().any(|r| r.pos == "NNP"));
}
