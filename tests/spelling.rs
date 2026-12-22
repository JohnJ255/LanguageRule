use languagerule::{Language, Speller};
use std::path::Path;

#[test]
fn suggestions_are_dictionary_words_in_both_encodings() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    for (lang, word, typo) in [
        (Language::English, "window", "widnow"),
        (Language::Russian, "книга", "кнгиа"),
    ] {
        let s = Speller::load(Path::new(&root), lang).unwrap();
        assert!(s.accepts(word));
        assert!(!s.accepts(typo));
        let suggestions = s.replacements(typo);
        assert!(suggestions.iter().any(|v| v == word), "{suggestions:?}");
        assert!(suggestions
            .iter()
            .all(|v| v.split_whitespace().all(|w| s.accepts(w))));
    }
}
