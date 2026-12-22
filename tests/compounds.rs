use languagerule::{Checker, Language, Lexicon, YoPolicy};
use std::{collections::HashSet, path::Path, sync::Arc};

#[test]
fn productive_compounds_inherit_only_the_licensed_heads_inflections() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    for lang in [Language::Russian, Language::English] {
        let lex = Lexicon::load(Path::new(&root), lang).unwrap();
        let (pairs, unknown): (&[(&str, &str, &str)], &[&str]) = if lang == Language::Russian {
            (
                &[
                    ("русско-испанского", "русско-испанский", "русско-испанскими"),
                    (
                        "испанско-немецкими",
                        "испанско-немецкий",
                        "испанско-немецкая",
                    ),
                    (
                        "англо-португальской",
                        "англо-португальский",
                        "англо-португальские",
                    ),
                ],
                &[
                    "русско-испанкский",
                    "книжно-испанский",
                    "русско-жаркий",
                    "русско-испанка",
                    "русско-русский",
                    "две-русско-испанский",
                    "испански-немецкая",
                ],
            )
        } else {
            (
                &[
                    ("showerheads", "showerhead", "showerhead"),
                    ("doorframe", "doorframe", "doorframes"),
                    ("washcloth", "washcloth", "washcloths"),
                ],
                &[
                    "showershead",
                    "showerheaded",
                    "shoerhead",
                    "gardenhead",
                    "headshower",
                    "treeguard",
                    "showerframe",
                    "showerheadguard",
                ],
            )
        };
        for &(word, lemma, other) in pairs {
            let readings = lex.analyze(word);
            assert!(!readings.is_empty(), "{word}");
            assert!(
                readings.iter().all(|r| {
                    r.lemma == lemma
                        && if lang == Language::English {
                            r.pos.starts_with("NN")
                        } else {
                            r.pos.starts_with("ADJ:Posit:")
                        }
                }),
                "{word}: {readings:?}"
            );
            let forms = lex.forms(word);
            assert_eq!(forms.status, "confirmed", "{word}: {forms:?}");
            assert_eq!(forms.lemma.as_deref(), Some(lemma));
            assert!(forms.forms.contains(other), "{word}: {forms:?}");
            assert!(!forms.forms.contains(word));
            assert!(forms
                .forms
                .iter()
                .all(|form| lex.analyze(form).iter().all(|r| r.lemma == lemma)));
        }
        for word in unknown {
            assert!(lex.analyze(word).is_empty(), "{word}");
            assert_eq!(lex.forms(word).status, "unknown", "{word}");
        }
    }
}

#[test]
fn spelling_exceptions_are_local_and_require_independent_evidence() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&root);
    for lang in [Language::Russian, Language::English] {
        let engine = Checker::load(root, Arc::new(Lexicon::load(root, lang).unwrap())).unwrap();
        let (id, clean, errors): (&str, &[&str], &[(&str, &str)]) = if lang == Language::Russian {
            // Mixed scripts retain the more specific XML rule. Disabling it
            // must still expose the underlying dictionary miss.
            for word in ["QРS", "Кoмпьютер"] {
                // Cyrillic Р; Latin o
                let text = format!("Вот {word}.");
                for (skip, expected) in [
                    (HashSet::new(), "Latin_letters"),
                    (HashSet::from(["Latin_letters"]), "MORFOLOGIK_RULE_RU_RU"),
                ] {
                    let hits = engine.check(&text, &skip, &HashSet::new()).unwrap();
                    assert!(
                        hits.iter().any(|m| m.rule.id == expected
                            && m.offset == 4
                            && m.length == word.encode_utf16().count()),
                        "{text}: {hits:?}"
                    );
                }
            }
            (
                "MORFOLOGIK_RULE_RU_RU",
                &[
                    "Пришла Мария Фарвенталь.",
                    "Фарвенталь Голубев вышел.",
                    "Мы посетили Meridian Press вчера.",
                    "Здесь есть поддержка QRS и OpenMeridian.",
                ],
                &[
                    ("🙂 Мария Фарвенталь написала Фарвенталь.", "Фарвенталь"),
                    ("К нам пришёл Александр Пушкн.", "Пушкн"),
                    ("Вот Фарвенталь.", "Фарвенталь"),
                    ("Пришла Анна. Фарвенталь ждёт.", "Фарвенталь"),
                    ("Инженер выбрал Meridian.", "Meridian"),
                    ("Мы проверили Openmeridian.", "Openmeridian"),
                    ("QRS.", "QRS"),
                ],
            )
        } else {
            (
                "MORFOLOGIK_RULE_EN_US",
                &[
                    "Meet Elena Calenbrook.",
                    "Norvandar Smith arrived.",
                    "The moss-covered wall fell.",
                    "They found a glass‑coated panel.",
                    "We need a water-saving device.",
                ],
                &[
                    ("🙂 George Calenbrook wrote Calenbrook.", "Calenbrook"),
                    ("Elena Smiith arrived.", "Smiith"),
                    ("The Calenbrook vanished.", "Calenbrook"),
                    ("I met Elena. Calenbrook spoke.", "Calenbrook"),
                    ("The moss-coverred wall fell.", "moss-coverred"),
                    ("We painted a copper-bucket lid.", "copper-bucket"),
                    ("The moss-covered.", "moss-covered"),
                    ("A water-saving. Device.", "water-saving"),
                    ("A raain-soaked garden.", "raain-soaked"),
                    ("A swiftly-painted wall.", "swiftly-painted"),
                ],
            )
        };
        for &text in clean {
            let hits = engine
                .check(text, &HashSet::new(), &HashSet::new())
                .unwrap();
            assert!(hits.iter().all(|m| m.rule.id != id), "{text}: {hits:?}");
        }
        for &(text, marked) in errors {
            let hits = engine
                .check(text, &HashSet::new(), &HashSet::new())
                .unwrap();
            let spans: Vec<_> = hits
                .iter()
                .filter(|m| m.rule.id == id)
                .map(|m| (m.offset, m.length))
                .collect();
            let (prefix, _) = text.rsplit_once(marked).unwrap();
            assert_eq!(
                spans,
                [(prefix.encode_utf16().count(), marked.encode_utf16().count())],
                "{text}: {hits:?}"
            );
        }
        let (text, marked) = errors[0];
        for (disabled, personal) in [
            (HashSet::new(), HashSet::from([marked.to_lowercase()])),
            (HashSet::from([id]), HashSet::new()),
        ] {
            let hits = engine.check(text, &disabled, &personal).unwrap();
            assert!(hits.iter().all(|m| m.rule.id != id), "{text}: {hits:?}");
        }
    }
}

#[test]
fn productive_compounds_require_a_compatible_construction_not_two_dictionary_hits() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&root);
    let engine = Checker::load(
        root,
        Arc::new(Lexicon::load(root, Language::Russian).unwrap()),
    )
    .unwrap();
    let disabled = HashSet::from(["MissingYO"]);
    let join = "LR_RU_JOIN_HYPHEN";
    for (text, marked, standard, strict) in [
        (
            "🙂 Вот красно желтая ткань.",
            "красно желтая",
            "красно-желтая",
            "красно-жёлтая",
        ),
        (
            "На столе лежат сине зелёные ленты.",
            "сине зелёные",
            "сине-зелёные",
            "сине-зелёные",
        ),
        (
            "Мы шли по бело синей дорожке.",
            "бело синей",
            "бело-синей",
            "бело-синей",
        ),
        (
            "Она взяла ярко желтый шарф.",
            "ярко желтый",
            "ярко-желтый",
            "ярко-жёлтый",
        ),
    ] {
        let (before, after) = text.split_once(marked).unwrap();
        for (yo, skip, expected) in [
            (YoPolicy::Optional, HashSet::new(), standard),
            (YoPolicy::Consistent, HashSet::new(), strict),
            (YoPolicy::Consistent, disabled.clone(), standard),
        ] {
            let hits = engine
                .check_with_yo(text, &skip, &HashSet::new(), yo)
                .unwrap();
            let hit = hits
                .iter()
                .find(|m| m.rule.id == join)
                .unwrap_or_else(|| panic!("{text}: {hits:?}"));
            assert_eq!(
                (hit.offset, hit.length),
                (before.encode_utf16().count(), marked.encode_utf16().count())
            );
            assert_eq!(hit.replacements[0].value, expected, "{hits:?}");
            let fixed = format!("{before}{expected}{after}");
            let clean = engine
                .check_with_yo(&fixed, &skip, &HashSet::new(), yo)
                .unwrap();
            assert!(
                clean
                    .iter()
                    .all(|m| m.rule.id != join && m.rule.id != "MissingYO"),
                "{fixed}: {clean:?}"
            );
        }
        for (skip, personal) in [
            (HashSet::from([join]), HashSet::new()),
            (
                HashSet::new(),
                HashSet::from([marked.split_once(' ').unwrap().0.to_string()]),
            ),
        ] {
            let hits = engine.check(text, &skip, &personal).unwrap();
            assert!(hits.iter().all(|m| m.rule.id != join), "{text}: {hits:?}");
        }
    }
    for text in [
        "Солнце красно от дыма.",
        "Было видно белое поле.",
        "Он говорил красно и долго.",
        "Он читал громко синие строки.",
        "Там висели сине красная ленты.",
        "Вдали виднелись бело синий купола.",
        "Небо было красно. Жёлтые листья падали.",
        "Вижу сине-зелёный шарф.",
    ] {
        let hits = engine.check(text, &disabled, &HashSet::new()).unwrap();
        assert!(hits.iter().all(|m| m.rule.id != join), "{text}: {hits:?}");
    }
    // The spelling dictionary may only list the nominative of a
    // two-part place name. Its inflection must retain both capitals.
    for (word, expected) in [
        ("санкт-Петербурге", "Санкт-Петербурге"),
        ("Санкт-петербургом", "Санкт-Петербургом"),
        ("нью-Йорка", "Нью-Йорка"),
        ("Нью-йорке", "Нью-Йорке"),
        ("Санкт‑петербургу", "Санкт‑Петербургу"),
    ] {
        let text = format!("🙂 Вот {word}.");
        let id = "MORFOLOGIK_RULE_RU_RU";
        let hits = engine.check(&text, &disabled, &HashSet::new()).unwrap();
        let hit = hits
            .iter()
            .find(|m| m.rule.id == id)
            .unwrap_or_else(|| panic!("{text}: {hits:?}"));
        assert_eq!((hit.offset, hit.length), (7, word.encode_utf16().count()));
        assert_eq!(hit.replacements[0].value, expected, "{hits:?}");
        for (sample, skip, personal) in [
            (
                format!("🙂 Вот {expected}."),
                disabled.clone(),
                HashSet::new(),
            ),
            (text.clone(), HashSet::from([id]), HashSet::new()),
            (
                text.clone(),
                disabled.clone(),
                HashSet::from([word.to_string()]),
            ),
        ] {
            let other = engine.check(&sample, &skip, &personal).unwrap();
            assert!(other.iter().all(|m| m.rule.id != id), "{sample}: {other:?}");
        }
    }
    let samples = [
        (true, "Санкт-Петербрга"),
        (true, "Нью-Йоркк"),
        (true, "Санкт-учителем"),
        (false, "Санкт-Петербург"),
        (false, "Нью-Йорк"),
        (false, "Санкт-Петербурга"),
        (false, "Нью-Йорком"),
        (true, "человек-вампиром"),
        (true, "красно-жолтый"),
        (true, "рыже-бегал"),
        (true, "всё-же"),
        (true, "пол-литр"),
        (true, "пол-апельсин"),
        (true, "пол-моста"),
        (false, "пол-апельсина"),
        (false, "пол-лимона"),
        (false, "пол‑яблока"),
        (true, "девочка-пилотами"),
        (true, "лилово-краснный"),
        (true, "сине-книге"),
        (true, "человек-вампирр"),
        (false, "красно-жёлтый"),
        (false, "красно-желтого"),
        (false, "красно-жёлтыми"),
        (false, "сине-лиловая"),
        (false, "светло-зелёное"),
        (false, "бело-сине-красным"),
        (false, "человек-вампир"),
        (false, "человека-вампира"),
        (false, "человеку-вампиру"),
        (false, "людьми-вампирами"),
        (false, "девочка-пилот"),
        (false, "кот-волшебник"),
        (false, "тёмно‑синие"),
        (false, "человек‐вампир"),
    ];
    for (error, word) in samples {
        let text = format!("🌘 Вот {word}.");
        let hits = engine.check(&text, &disabled, &HashSet::new()).unwrap();
        let spelling = hits.iter().find(|m| m.rule.id == "MORFOLOGIK_RULE_RU_RU");
        assert_eq!(spelling.is_some(), error, "{word}: {hits:?}");
        if let Some(hit) = spelling {
            assert_eq!(
                (hit.offset, hit.length),
                (7, word.encode_utf16().count()),
                "{word}"
            );
        }
    }
    for (word, expected) in [
        ("человеку-вампирр", "человеку-вампиру"),
        ("человек-вампирр", "человек-вампир"),
        ("полапельсина", "пол-апельсина"),
    ] {
        let hits = engine
            .check(&format!("Вот {word}."), &disabled, &HashSet::new())
            .unwrap();
        let spelling = hits
            .iter()
            .find(|m| m.rule.id == "MORFOLOGIK_RULE_RU_RU")
            .unwrap();
        assert_eq!(
            spelling.replacements.first().map(|r| r.value.as_str()),
            Some(expected),
            "{spelling:?}"
        );
    }
}
