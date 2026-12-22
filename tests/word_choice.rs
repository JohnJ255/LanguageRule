use languagerule::{CheckLevel, Checker, Language, Lexicon, WordChoice, YoPolicy};
use std::{collections::HashSet, path::Path, sync::Arc};

fn verify(lang: Language, positives: &[(&str, &str, &str)], controls: &[&str]) {
    let data = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let lex = Lexicon::load(root, lang).unwrap();
    let checker = Checker::load(root, Arc::new(lex)).unwrap();
    let hints = |text: &str| {
        checker
            .check_with_word_choice(
                text,
                &HashSet::new(),
                &HashSet::new(),
                YoPolicy::Optional,
                CheckLevel::Default,
                WordChoice::Strict,
            )
            .unwrap()
            .into_iter()
            .filter(|m| m.rule.category.id == "WORD_CHOICE")
            .collect::<Vec<_>>()
    };
    for &(text, source, target) in positives {
        let hits = hints(text);
        let (before, _) = text.split_once(source).unwrap();
        assert_eq!(hits.len(), 1, "{text}: {hits:?}");
        let hit = &hits[0];
        assert_eq!(hit.offset, before.encode_utf16().count(), "{text}");
        assert_eq!(hit.length, source.encode_utf16().count(), "{text}");
        assert_eq!(hit.replacements.len(), 1, "{text}");
        assert_eq!(hit.replacements[0].value, target, "{text}");
        assert!(
            hints(&text.replacen(source, target, 1)).is_empty(),
            "{text}"
        );
    }
    for &text in controls {
        assert!(hints(text).is_empty(), "{text}");
    }
}

#[test]
fn governed_case_and_optional_modifiers_preserve_independent_evidence() {
    verify(
        Language::Russian,
        &[
            ("🙂 Мы сварили острый овощной сук.", "сук", "суп"),
            ("Повар разогрел густой рыбный сук.", "сук", "суп"),
            ("Я взял ломтик тёплого пшеничного хлева.", "хлева", "хлеба"),
            ("Гости съели три порции куриного сука.", "сука", "супа"),
            ("Белый код мяукнул.", "код", "кот"),
            ("Они возвели деревянный двухэтажный том.", "том", "дом"),
        ],
        &[
            "Повар разогрел густой рыбный\nсук.",
            "Повар разогрел густой, рыбный сук.",
            "Я увидел на дереве куриный сук.",
            "Повар разогрел густой рыбного сук.",
            "Повар разогрел густого рыбный сук.",
            "Они возвели деревянного двухэтажный том.",
            "Я взял ломтик тёплого пшеничного хлева для скота.",
            "В дождь я натянула шерстяную папку на голову.",
            "Тёплая папка лежала на полке.",
            "Он купил балет для всей семьи.",
            "Они обсуждали новый том.",
            "Первый том был о деревянных домах.",
            "Он выбрал узор и цвет.",
            "Наш рыжий код доступа вызвал улыбку.",
            "Цвет шкафа называется молочный дуб.",
            "От ветра зашатался больной дуб.",
            "Спросонья пошире открыл кот глаза.",
        ],
    );
}

#[test]
fn english_frames_need_the_whole_governor_group_and_respect_noun_heads() {
    verify(
        Language::English,
        &[
            ("🙂 She cut three slices of rye breed.", "breed", "bread"),
            ("I found a loaf of sourdough breed.", "breed", "bread"),
            ("She paused to catch her bath.", "bath", "breath"),
            (
                "He slipped his litter into a sealed envelope.",
                "litter",
                "letter",
            ),
            ("I signed it with my sister’s fountain pan.", "pan", "pen"),
            ("We wanted a pot of hot green sea.", "sea", "tea"),
        ],
        &[
            "We wanted a pot of hot green sea salt.",
            "She wanted a cup of black sea urchin soup.",
            "She handed me a cup of black sea sediment.",
            "They took a deep bath.",
            "She paused to catch her bath towel.",
            "She paused by the bath.",
            "We held a sample of the litter in an envelope.",
            "We found some litter inside a sealed envelope.",
            "To collect samples he slipped his litter into a sealed envelope.",
            "He slipped his litter. Inside the envelope was a note.",
            "I found a loaf of sourdough\nbreed.",
            "A shaft of right angles would be awkward.",
            "The dog was the last of its breed.",
            "He took the car to a repair shop.",
            "The bus came to a shop.",
            "The waiter brought us the ball.",
            "She was on the plain near the airport.",
            "He left the meat in the front row.",
            "His belt was still loose.",
        ],
    );
}
