use languagerule::{valid_word, Language, Lexicon};
use std::path::Path;

#[test]
fn words_are_bounded_letter_sequences() {
    for word in ["Jean-Luc", "can't", "д’Артаньян", &"б".repeat(128)] {
        assert!(valid_word(word));
    }
    for word in ["", "-word", "two words", "a--b", "cat2", &"б".repeat(129)] {
        assert!(!valid_word(word));
    }
}

#[test]
fn unknown_and_homonymous_inputs_do_not_acquire_forms() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    for (lang, known, base, other, ambiguous, unknown) in [
        (
            Language::English,
            "Children",
            "child",
            "child",
            "saw",
            "xqizprax",
        ),
        (
            Language::Russian,
            "Книгой",
            "книга",
            "книги",
            "стали",
            "хрявузь",
        ),
    ] {
        let lex = Lexicon::load(Path::new(&root), lang).unwrap();
        assert_eq!(lex.forms(unknown).status, "unknown");
        assert_eq!(lex.forms(ambiguous).status, "ambiguous");
        let group = lex.forms(known);
        assert_eq!(group.lemma.as_deref(), Some(base));
        assert!(group.forms.contains(other), "{group:?}");
        assert!(!group.forms.contains(&known.to_lowercase()));
        for word in group.forms {
            let readings = lex.analyze(&word);
            assert!(!readings.is_empty() && readings.iter().all(|r| r.lemma == base));
        }
    }
}
