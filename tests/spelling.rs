use languagerule::{Language, Speller};
use std::{collections::HashSet, path::Path};

#[test]
fn suggestions_are_dictionary_words_in_both_encodings() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    for (lang, word, typo, extra, only) in [
        (Language::English, "window", "widnow", "lanttern", "lantern"),
        (Language::Russian, "книга", "кнгиа", "нащупол", "нащупал"),
    ] {
        let s = Speller::load(Path::new(&root), lang).unwrap();
        assert!(s.accepts(word));
        assert!(!s.accepts(typo));
        let suggestions = s.replacements(typo);
        assert!(suggestions.iter().any(|v| v == word), "{suggestions:?}");
        assert!(suggestions
            .iter()
            .all(|v| v.split_whitespace().all(|w| s.accepts(w))));
        // A close match should not drag in an unrelated distance-two tail.
        assert_eq!(s.replacements(extra), [only]);
    }
}

#[test]
fn frequent_neighbors_do_not_hide_strong_edit_evidence() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    for (lang, cases) in [
        (
            Language::Russian,
            &[
                ("хачу", "хочу"),
                ("ХАЧУ", "ХОЧУ"),
                ("пришол", "пришёл"),
                ("шопот", "шёпот"),
                ("жосткий", "жёсткий"),
                ("жолтые", "жёлтые"),
                ("длинее", "длиннее"),
                ("выспатся", "выспаться"),
                ("краюю", "краю"),
                ("молодыы", "молоды"),
                ("Зделай", "Сделай"),
                ("спешыт", "спешит"),
                ("падежы", "падежи"),
                ("остановилса", "остановился"),
                ("развернулса", "развернулся"),
                ("кнгиу", "книгу"),
                ("врядли", "вряд ли"),
                ("малако", "молоко"),
            ][..],
        ),
        (
            Language::English,
            &[
                ("litle", "little"),
                ("stafing", "staffing"),
                ("beautifuly", "beautifully"),
                ("comming", "coming"),
                ("LITLE", "LITTLE"),
                ("elefant", "elephant"),
                ("Bordo", "Bordeaux"),
                ("Romme", "Rome"),
                ("Gredn", "Green"),
                ("pictuer", "picture"),
                ("freind", "friend"),
                ("garentee", "guarantee"),
                ("linnguitics", "linguistics"),
            ][..],
        ),
    ] {
        let s = Speller::load(Path::new(&root), lang).unwrap();
        for &(typo, expected) in cases {
            assert!(!s.accepts(typo), "{typo}");
            let options = s.replacements(typo);
            assert_eq!(
                options.first().map(String::as_str),
                Some(expected),
                "{typo}: {options:?}"
            );
            assert!(options.len() <= 20);
            assert_eq!(options.iter().collect::<HashSet<_>>().len(), options.len());
            for option in options {
                assert_ne!(option, typo);
                assert!(
                    option.split_whitespace().all(|piece| s.accepts(piece)),
                    "{typo}: {option}"
                );
            }
        }
    }
}
