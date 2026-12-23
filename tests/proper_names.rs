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
        "We met Queen Norvandar.",
        "King Gongmin smiled.",
        "We thanked President Yudhoyono.",
        "We spoke of Emperor Shōwa.",
        "The mayor replaced Mojmír I with a council.",
        "The story of Thutmose III ended.",
        "Ramesses II entered the hall.",
        "Nigel Farage spoke.",
        "We saw Sara Errani.",
        "I joined Élodie. Élodie arrived.",
        "Élodie arrived. We escorted Élodie.",
        "We wrote to Irène Joliot-Curie.",
        "Frédéric Joliot-Curie returned.",
        "Later, Joliot-Curie allowed her to leave.",
        "I met Ada Norvandar-Jackson.",
        "I met Ada Norvandar-Smith.",
        "I met Ada Jackson‑Norvandar.",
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
        ("We spoke of Smiith II.", "Smiith"),
        ("I helped Emperor Smiith.", "Smiith"),
        ("We spoke of Norvandar I saw yesterday.", "Norvandar"),
        ("I joined Élodie.", "Élodie"),
        ("I saw Farage.", "Farage"),
        ("I saw the Joliot-Curie report.", "Joliot-Curie"),
        ("I met Ada Washignton-Parker.", "Washignton-Parker"),
        ("I met Ada Parker-Washingtn.", "Parker-Washingtn"),
        ("I met Ada Smіth-Parker.", "Smіth-Parker"), // Cyrillic i
        ("I met Frédéric Smiith-Parker.", "Smiith-Parker"),
        ("I met Ada\nNorvandar-Jackson.", "Norvandar-Jackson"),
        ("I met Ada Norvandar-Town.", "Norvandar-Town"),
        ("I met Ada Norvandar-Village.", "Norvandar-Village"),
        ("I met Ada Norvandar-House.", "Norvandar-House"),
        ("We arrived in Yorck village.", "Yorck"),
        ("I saw Johhn.", "Johhn"),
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

#[test]
fn a_summons_needs_an_independent_subject_and_an_unbroken_verb_phrase() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let data = Path::new(&root);
    let lex = Arc::new(Lexicon::load(data, Language::Russian).unwrap());
    let engine = Checker::load(data, lex).unwrap();
    for (text, alert) in [
        ("Сэли вошла. Мать позвала к телефону Сэли.", None),
        (
            "Секретарь пригласил к микрофону Киоро. Киоро улыбнулась.",
            None,
        ),
        ("Мать позвала к телефону Сэли.", Some("Сэли")),
        ("Сэли вошла. Я подошёл к телефону Сэли.", Some("Сэли")),
        ("Сэли вошла. Мать позвала к телефону\nСэли.", Some("Сэли")),
        (
            "Мариюу вошла. Мать позвала к телефону Мариюу.",
            Some("Мариюу"),
        ),
    ] {
        let actual = engine
            .check(text, &Default::default(), &Default::default())
            .unwrap()
            .into_iter()
            .filter(|m| m.rule.id == "MORFOLOGIK_RULE_RU_RU")
            .map(|m| (m.offset, m.length))
            .collect::<Vec<_>>();
        let expected = alert
            .map(|word| {
                text.match_indices(word)
                    .map(|(i, w)| (text[..i].encode_utf16().count(), w.encode_utf16().count()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        assert_eq!(actual, expected, "{text}");
    }
}
