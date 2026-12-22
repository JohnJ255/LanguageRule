use languagerule::{Language, Speller};
use std::{collections::HashSet, path::Path};

#[test]
fn restoring_an_interior_letter_does_not_displace_other_typo_classes() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let s = Speller::load(Path::new(&root), Language::Russian).unwrap();
    // Synthetic words, not external evaluation data. Visit all interior
    // deletions, plus a deterministic swap, duplication and substitution
    // per word. A typo that is itself a dictionary word is not a misspelling.
    let words = "дорога трава время форма столик ручка книга деревня история письмо школа телефон
    человек утром когда думать сегодня завтра комната слово место правда деньги ответ кофейник
    туристка бумага работа семья линия встреча дорога приём магазин традиция речь Москва
    ветка окно костёр новый светлый дождь свет снег погода улыбка мышка дневник фотография
    самый первый другой весёлый зелёный окно большой полный маленький хороший лёгкий сладкий родной
    звонить сидеть лежать выйти найти делать написать увидеть пришёл пришла можем любит знаешь
    считать работает стояли читать хотели считаю конечно впереди никогда сейчас просто действительно
    ещё дальше всегда тоже верно снова только значит можно сердце руки дерево взгляд ребёнок
    учёный ёлка учёба земля воздух свобода время лодка песня жизнь встреча праздник наука
    октябрь потом город было закон люди правительство история любовь часть снова каждый нужно
    школа светлая книги улице голову море работе друзья будут слова ветра ночью умный маленькая
    большой здании театр важный скорее ворота родители заметил рассказал пример наконец";
    let substitutions: Vec<_> = "аминорстпекл".chars().collect();
    let mut scores = [[0usize; 4]; 4];
    let mut seen = HashSet::new();
    for (n, word) in words.split_whitespace().enumerate() {
        if !seen.insert(word) {
            continue;
        }
        assert!(s.accepts(word), "{word}");
        let orig: Vec<_> = word.chars().collect();
        let position = 1 + ((n * 17 + 5) % (orig.len() - 2));
        for (op, score) in scores.iter_mut().enumerate() {
            for i in 1..orig.len() - 1 {
                if op != 0 && i != position {
                    continue;
                }
                let mut v = orig.clone();
                match op {
                    0 => {
                        v.remove(i);
                    }
                    1 => v.swap(i, i + 1),
                    2 => v.insert(i, orig[i]),
                    _ => v[i] = substitutions[(i + n) % substitutions.len()],
                }
                let typo = String::from_iter(v);
                if s.accepts(&typo) {
                    continue;
                }
                let options = s.replacements(&typo);
                let rank = options.iter().position(|candidate| candidate == word);
                score[0] += 1;
                score[1] += usize::from(rank == Some(0));
                score[2] += usize::from(rank.is_some_and(|i| i < 3));
                score[3] += usize::from(rank.is_some());
            }
        }
    }
    // Attempts, top-1, top-3, anywhere. Before prioritising internal omissions:
    // [525, 324, 458, 523]; keep the other three pre-change floors intact.
    let floors = [
        [525, 406, 475, 523],
        [141, 137, 141, 141],
        [144, 142, 144, 144],
        [123, 99, 115, 123],
    ];
    for (actual, floor) in scores.iter().zip(floors) {
        assert_eq!(actual[0], floor[0], "{scores:?}");
        assert!(
            actual.iter().zip(floor).all(|(&n, min)| n >= min),
            "{scores:?}"
        );
    }
    println!("Russian typo profiles (attempts, top-1, top-3, any): {scores:?}");
}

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
                ("телфон", "телефон"),
                ("ДЕНГИ", "ДЕНЬГИ"),
                ("Слво", "Слово"),
                ("ребнок", "ребёнок"),
                ("зелный", "зелёный"),
                ("костр", "костёр"),
                ("учёа", "учёба"),
                ("руик", "руки"),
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
