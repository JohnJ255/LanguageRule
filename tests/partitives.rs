use languagerule::{tokenize, Language, Lexicon};
use std::{env, path::Path};

#[test]
fn quantified_phrases_keep_their_own_head_and_number() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&data), Language::English).unwrap();
    for (text, head, end) in [
        (
            "A number of chemical and biological hazards exist.",
            "hazards",
            "E-NP-plural",
        ),
        (
            "We found a bunch of star like patterns.",
            "patterns",
            "E-NP-plural",
        ),
        (
            "I have a lot of design work to finish.",
            "work",
            "E-NP-singular",
        ),
        (
            "We read a couple of books Alice recommended.",
            "books",
            "E-NP-plural",
        ),
        (
            "I have a lot of ideas John, can we talk?",
            "ideas",
            "E-NP-plural",
        ),
        ("A lot of children like games.", "children", "E-NP-plural"),
        (
            "We saw a number of mistake and other problems.",
            "mistake",
            "E-NP-singular",
        ),
        ("We bought a bunch of flower.", "flower", "E-NP-singular"),
        (
            "We took a lot of photos. Tom arrived.",
            "photos",
            "E-NP-plural",
        ),
    ] {
        let words = tokenize(&lex, text);
        let start = words.iter().position(|t| t.lower == "of").unwrap() + 1;
        let actual = words[start..]
            .iter()
            .find(|t| t.chunks.iter().any(|c| c.starts_with("E-NP-")));
        assert!(
            actual.is_some_and(|t| t.raw == head && t.chunks.contains(&end)),
            "{text}: {words:?}"
        );
    }
}
