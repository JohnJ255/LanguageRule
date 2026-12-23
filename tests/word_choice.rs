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
            ("Мальчик надвинул папку на самые брови.", "папку", "шапку"),
            (
                "Контролёр проверил ваш электронный балет.",
                "балет",
                "билет",
            ),
            ("Я попросил чашку мятного часа.", "часа", "чая"),
            (
                "Палатка стояла у подножия гранитной шкалы.",
                "шкалы",
                "скалы",
            ),
            ("Уберите грибной сук с плиты.", "сук", "суп"),
            ("Этот ветхий том скоро снесут.", "том", "дом"),
            ("Нанесите на зубную шутку пасту.", "шутку", "щётку"),
            ("В подъезде внезапно погас цвет.", "цвет", "свет"),
            ("Голодный полк держал в зубах добычу.", "полк", "волк"),
            ("За ошибку вычли ровно один бал.", "бал", "балл"),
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
            "Он надвинул папку с рисунками на самый край стола.",
            "Спасаясь от ливня, Иван натянул папку на уши.",
            "Хореограф проверил наш детский балет.",
            "Почти два часа я ждал чашку чая.",
            "На поверхности отвесной шкалы прибора видны деления.",
            "Сними сухой сук с огня.",
            "Этот старый том скоро снесут в библиотеку.",
            "Он рассказал зубную шутку стоматологу.",
            "В зале погас цвет на экране.",
            "В зале погас цвет гранита на картине.",
            "В подъезде внезапно погас\nцвет.",
            "На рассвете серый полк держал оборону.",
            "Организатор добавил ещё один бал в расписание.",
            "За год они сняли один бал во дворце.",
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
            ("The envelope held a typed litter.", "litter", "letter"),
            ("We brushed sand from our shows.", "shows", "shoes"),
            ("Solar panels convert right into energy.", "right", "light"),
            ("Could you bring the ball for table 12?", "ball", "bill"),
            ("He brewed a cup of Lady Grey sea.", "sea", "tea"),
            (
                "Cover one of your ears and read the top row.",
                "ears",
                "eyes",
            ),
            ("The swimmer held his bath underwater.", "bath", "breath"),
            ("A plain landed on the main runway.", "plain", "plane"),
            ("My reserved meat was 27C.", "meat", "seat"),
            ("I signed the form with my pan.", "pan", "pen"),
            ("We replaced the rear disc breaks.", "breaks", "brakes"),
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
            "The envelope contained a sample of kitten litter.",
            "The envelope held a typed litter report.",
            "They cleaned their television shows of offensive references.",
            "The solar panels convert right angles into curves.",
            "Turn off the right panel.",
            "The left solar panels convert right into electricity.",
            "Could you bring the ball for table tennis?",
            "Could you bring the ball for table 3 at the snooker tournament?",
            "We brought a cup of Earl Grey sea salt.",
            "Cover one of your ears and read the top line aloud to test your hearing.",
            "The swimmer held his bath towel under his arm.",
            "Her plain dark coat was too warm.",
            "The meat was 27C.",
            "The assigned meat is 12 kg.",
            "The assigned meat is 12A3.",
            "The assigned meat is 12 A.",
            "I signed the form with my pan on the stove in the kitchen.",
            "The mechanic took short breaks between repairs.",
        ],
    );
}
