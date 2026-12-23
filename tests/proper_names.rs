use languagerule::{Checker, Language, Lexicon};
use std::{path::Path, sync::Arc};

#[test]
fn names_between_anchors_are_local_and_keep_close_stem_corrections_visible() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let data = Path::new(&root);
    let lex = Arc::new(Lexicon::load(data, Language::English).unwrap());
    let engine = Checker::load(data, lex).unwrap();
    let alerts = |text: &str| {
        engine
            .check(text, &Default::default(), &Default::default())
            .unwrap()
            .into_iter()
            .filter(|m| m.rule.id == "MORFOLOGIK_RULE_EN_US")
            .map(|m| (m.offset, m.length))
            .collect::<Vec<_>>()
    };
    for text in [
        "I work at Meravelli’s restaurant.",
        "We stopped near Kelvonar's bakery.",
        "The Nordwaldhall's concert hall opens today.",
        "We camped near Calenbrook village.",
        "The bus stopped in Velmora town.",
        "They moved to Norvandar district.",
        "His colleague Kelvonar could help us.",
        "Her friend Velmora called us.",
    ] {
        assert_eq!(alerts(text), [], "{text}");
    }
    for (text, error) in [
        ("We stayed at Washignton's hotel.", "Washignton's"),
        ("We stayed at Washingtn’s hotel.", "Washingtn’s"),
        ("They met at Emmily's restaurant.", "Emmily's"),
        ("They came from Lnodon town.", "Lnodon"),
        ("We camped near Michigann village.", "Michigann"),
        ("Her friend Smiith arrived.", "Smiith"),
        ("Her friend Kelvonar.", "Kelvonar"),
        ("Her book Kelvonar arrived.", "Kelvonar"),
        ("He stayed at Kelvonar's desk.", "Kelvonar's"),
        ("I liked Kelvonar's bakery.", "Kelvonar's"),
        ("They saw Calenbrook village.", "Calenbrook"),
        ("I work at Meravelli’s\nrestaurant.", "Meravelli’s"),
        ("I work at Meravellі’s restaurant.", "Meravellі’s"), // Cyrillic i
        ("The bus stopped in Velmora\ntown.", "Velmora"),
        ("They arrived in Calenbrook villages.", "Calenbrook"),
        (
            "They moved to Calenbrook district. I wrote Calenbrook.",
            "Calenbrook",
        ),
        (
            "🙂 I work at Meravelli’s restaurant. I like Meravelli’s food.",
            "Meravelli’s",
        ),
        ("We ate at Meravelli’s restaurant yestreday.", "yestreday"),
    ] {
        let (prefix, _) = text.rsplit_once(error).unwrap();
        assert_eq!(
            alerts(text),
            [(prefix.encode_utf16().count(), error.encode_utf16().count())],
            "{text}"
        );
    }
}
