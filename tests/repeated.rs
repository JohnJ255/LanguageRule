use languagerule::Packs;
use std::{collections::HashSet, env, path::Path};

const ID: &str = "LR_REPEATED_SENTENCE";

#[test]
fn only_adjacent_complete_prose_is_flagged_without_displacing_a_repair() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    for (lang, sentence, short, changed, novel) in [
        (
            "ru",
            "Ближе к вечеру над рекой поднялся густой туман.",
            "Я здесь.",
            "Ближе к вечеру над рекой поднялся белый туман.",
            "тумарин",
        ),
        (
            "en",
            "The children quietly walked along the river.",
            "I am here.",
            "The children quietly walked along the beach.",
            "lumiriver",
        ),
    ] {
        let packs = Packs::load(root, &root.join("languages"), Some(lang), false).unwrap();
        let checker = packs.by_code(lang).unwrap().checker.as_ref().unwrap();
        let run = |text: &str| {
            checker
                .check(text, &HashSet::new(), &HashSet::new())
                .unwrap()
        };
        let prefix = format!("🙂. {sentence} ");
        let text = format!("{prefix}{sentence}");
        let hits = run(&text);
        let repeats: Vec<_> = hits.iter().filter(|m| m.rule.id == ID).collect();
        assert_eq!(repeats.len(), 1, "{hits:?}");
        let hit = repeats[0];
        assert_eq!(hit.offset, prefix.encode_utf16().count());
        assert_eq!(hit.length, sentence.encode_utf16().count());
        assert_eq!(hit.rule.category.id, "REPETITIONS_STYLE");
        assert!(hit.replacements.is_empty());
        let disabled = checker
            .check(&text, &HashSet::from([ID]), &HashSet::new())
            .unwrap();
        assert!(disabled.iter().all(|m| m.rule.id != ID));

        let body = sentence.strip_suffix('.').unwrap();
        for clean in [
            format!("{short} {short}"),
            format!("{sentence} {changed}"),
            format!("{sentence} {short} {sentence}"),
            format!("{sentence}\n{sentence}"),
            format!("{sentence}\r\n\r\n{sentence}"),
            format!("{body}! {body}!"),
            format!("{body}? {body}?"),
            format!("{body}… {body}…"),
            format!("{sentence} {body}"),
            format!("— {short} {sentence} {sentence}"),
            format!("«{short} {sentence} {sentence} {short}»"),
            format!("\"{short} {sentence} {sentence} {short}\""),
            format!("“{short} {sentence} {sentence} {short}”"),
            format!("{sentence} {sentence}").to_uppercase(),
        ] {
            let other = run(&clean);
            assert!(other.iter().all(|m| m.rule.id != ID), "{clean}: {other:?}");
        }

        // A spelling diagnosis inside the second sentence takes priority.
        // Once the author accepts this word, only the style hint is needed.
        let (start, _) = body.rsplit_once(' ').unwrap();
        let sentence = format!("{start} {novel}.");
        let pair = format!("{sentence} {sentence}");
        let warnings = run(&pair);
        assert!(warnings.iter().all(|m| m.rule.id != ID), "{warnings:?}");
        assert_eq!(
            warnings
                .iter()
                .filter(|m| m.rule.id.starts_with("MORFOLOGIK_RULE_"))
                .count(),
            2,
            "{warnings:?}"
        );
        let accepted = checker
            .check(&pair, &HashSet::new(), &HashSet::from([novel.to_owned()]))
            .unwrap();
        assert!(accepted.iter().any(|m| m.rule.id == ID), "{accepted:?}");
    }
}
