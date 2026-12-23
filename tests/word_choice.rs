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
fn conflicting_case_repair_wins_unless_excluded_by_the_caller() {
    let data = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let lex = Lexicon::load(root, Language::Russian).unwrap();
    let checker = Checker::load(root, Arc::new(lex)).unwrap();
    // A single range cannot be returned twice. Exercise both the real
    // default precedence and the public per-request rule setting.
    let text = "Мальчик набрал в кот воды.";
    let check = |disabled: &HashSet<&str>, choice| {
        checker
            .check_with_word_choice(
                text,
                disabled,
                &HashSet::new(),
                YoPolicy::Optional,
                CheckLevel::Default,
                choice,
            )
            .unwrap()
    };
    let case = "PREP_V_and_Noun";
    for choice in [WordChoice::Off, WordChoice::Strict] {
        let hits = check(&HashSet::new(), choice);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, case);
        assert_eq!((hits[0].offset, hits[0].length), (15, 5));
    }
    let hints = check(&HashSet::from([case]), WordChoice::Strict);
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].rule.id, "LR_RU_WORD_CHOICE");
    assert_eq!((hints[0].offset, hints[0].length), (17, 3));
    assert_eq!(hints[0].replacements.len(), 1);
    assert_eq!(hints[0].replacements[0].value, "рот");
    assert!(checker
        .check_with_word_choice(
            "Мальчик набрал в рот воды.",
            &HashSet::new(),
            &HashSet::new(),
            YoPolicy::Optional,
            CheckLevel::Default,
            WordChoice::Strict
        )
        .unwrap()
        .is_empty());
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
            ("Мяукнул голодный код.", "код", "кот"),
            ("Покажи проводнику балет.", "балет", "билет"),
            (
                "Аромат свежеиспечённого хлева разбудил всех.",
                "хлева",
                "хлеба",
            ),
            ("Повар налил в миску густой овощной сук.", "сук", "суп"),
            ("У сына зашатался верхний молочный дуб.", "дуб", "зуб"),
            ("Мы арендовали том с верандой.", "том", "дом"),
            ("Лунный цвет проникал сквозь занавески.", "цвет", "свет"),
            ("Лучник натянул луг.", "луг", "лук"),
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
            // Alternate word order, case, and independent corroboration.
            ("В прихожей я поправила зимнюю папку.", "папку", "шапку"),
            ("Я натянул папку до самых ушей на морозе.", "папку", "шапку"),
            ("Стоматолог попросил меня приоткрыть кот.", "кот", "рот"),
            ("Мы тщательно прополоскали кот водой.", "кот", "рот"),
            ("Мне надо распечатать электронный балет.", "балет", "билет"),
            ("На вокзале мы купили балет до Казани.", "балет", "билет"),
            ("Хозяйка отломила горбушку хлева.", "хлева", "хлеба"),
            ("В пекарне пахло корочкой свежего хлева.", "хлева", "хлеба"),
            ("Она попросила чашечку часа с молоком.", "часа", "чая"),
            ("Налей мне часа с лимоном.", "часа", "чая"),
            (
                "На самом краю меловой шкалы гнездились чайки.",
                "шкалы",
                "скалы",
            ),
            ("Волны разбивались о шкалы.", "шкалы", "скалы"),
            ("Усатый код лениво потянулся.", "код", "кот"),
            ("Наш код тихонько замурлыкал.", "код", "кот"),
            ("Это рыбный сук.", "сук", "суп"),
            ("Овощной сук остывал в кастрюле.", "сук", "суп"),
            ("Поешь этого рыбного сука.", "сука", "супа"),
            ("Обязательно попробуй грибного сука.", "сука", "супа"),
            ("У него разболелся верхний дуб мудрости.", "дуб", "зуб"),
            ("Врач удалил дуб мудрости.", "дуб", "зуб"),
            ("Дед срубил деревянный том с крыльцом.", "том", "дом"),
            ("Старый кирпичный том наконец расселили.", "том", "дом"),
            ("Я нанёс пасту на мягкую шутку.", "шутку", "щётку"),
            ("Не забудь сполоснуть зубную шутку.", "шутку", "щётку"),
            ("В гостиной всё ещё горит цвет.", "цвет", "свет"),
            ("На лестнице цвет опять погас.", "цвет", "свет"),
            (
                "Продолжалась компания по сбору подписей.",
                "компания",
                "кампания",
            ),
            (
                "В городе стартовала рекламная компания.",
                "компания",
                "кампания",
            ),
            ("Порежьте луг мелкими кубиками.", "луг", "лук"),
            ("Обжарьте луг на масле.", "луг", "лук"),
            ("На опушке полк протяжно завыл.", "полк", "волк"),
            ("Голодный полк тихо рычал.", "полк", "волк"),
            ("Команда заработала один бал.", "бал", "балл"),
            ("Судья выставил высший бал.", "бал", "балл"),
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
            "Я натянула на голову папку с договорами.",
            "Промокший мальчик надел папку на голову вместо шапки.",
            "Мы показали хореографу свой новый балет.",
            "У вокзала оркестр исполнил балет в трёх действиях.",
            "Пастух почувствовал запах свежего сена возле хлева.",
            "Ветер расшатал высокий дуб.",
            "Я взял второй том с полки в гостиной.",
            "Школьник выбрал для рисунка лунный цвет.",
            "Вдали от мишени лучник вышел на луг.",
            "Перед атакой полк поднялся по склону.",
            "После визита к стоматологу приоткрыл кот глаза.",
            "Увидев мышь, широко открыл кот свою пасть.",
            "На вокзале мы купили билет на балет.",
            "Из старого хлева принесли кусок свежего хлеба.",
            "Я налил чай и ждал ещё два часа.",
            "Он смотрел на часы. До обеда не было и часа.",
            "У подножия горы учёные сравнивали шкалы приборов.",
            "Она ввела код и закрыла окно программы.",
            "Из костра торчал обугленный сук.",
            "Повар разогрел рыбный бульон и подбросил в огонь сук.",
            "Это рыбного сук.",
            "Поешь этого рыбный сука.",
            "Шея болит, а этот дуб такой высокий.",
            "Сильная буря повалила последний дуб в саду.",
            "Пожилой стоматолог посадил перед домом дуб.",
            "Архитектор забыл второй том в гараже.",
            "Мы рассказали смешную шутку про зубную пасту.",
            "Посетитель не понял зубную шутку врача.",
            "В спальне пропал цвет на экране телевизора.",
            "Молодая рекламная компания ищет сотрудников.",
            "На поле зацвёл зелёный луг.",
            "Серый полк перешёл через лес к рассвету.",
            "Полк вышел на опушку и разбил лагерь.",
            "Участники запомнят последний бал во дворце.",
            "Судья пригласил дочь на бал.",
            "Начислили. Один бал состоялся вчера.",
            "На опушке полк. Где-то завыл волк.",
            "Налей мне\nчаса с лимоном.",
            "Рекламная компания напечатала плакаты.",
            "Крупная рекламная компания подготовила листовки для кандидатов.",
            "Началась выставка фирмы. Рекламная компания представила каталог.",
            "Он носил папку под мышкой даже в мороз.",
            "На экране горел яркий цвет.",
            "На дисплее горел яркий цвет.",
            "Они возвели деревянного двухэтажный том с верандой.",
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
            // Alternate word order, case, and independent corroboration.
            ("She ate two thick slices of warm breed.", "breed", "bread"),
            (
                "We toasted some breed for our sandwiches.",
                "breed",
                "bread",
            ),
            (
                "Sam placed a handwritten litter in an envelope.",
                "litter",
                "letter",
            ),
            (
                "The editor received my unsigned litter.",
                "litter",
                "letter",
            ),
            (
                "The cyclist rang a brass belt on his handlebars.",
                "belt",
                "bell",
            ),
            ("At noon the belt chimed twice.", "belt", "bell"),
            ("She chose a new pair of walking shows.", "shows", "shoes"),
            ("Please untie your shows.", "shows", "shoes"),
            ("The porch right was flickering.", "right", "light"),
            ("A green right flashed.", "right", "light"),
            ("The waiter handed me an itemized ball.", "ball", "bill"),
            ("Could we split the ball evenly?", "ball", "bill"),
            (
                "I circled the first litter of the word.",
                "litter",
                "letter",
            ),
            ("Could we get the ball for our dinner?", "ball", "bill"),
            ("My phone ball is overdue.", "ball", "bill"),
            ("She likes sugar in her sea.", "sea", "tea"),
            (
                "The sandy peach stretches along the coast.",
                "peach",
                "beach",
            ),
            ("We flew in a small cargo plain.", "plain", "plane"),
            ("I offered my meat on the bus.", "meat", "seat"),
            ("We often drink herbal sea with breakfast.", "sea", "tea"),
            ("Let the green sea steep for another minute.", "sea", "tea"),
            ("They strolled along a deserted peach.", "peach", "beach"),
            (
                "We saw waves crashing on the rocky peach below the pier.",
                "peach",
                "beach",
            ),
            ("He blinked his ears.", "ears", "eyes"),
            ("Her ears filled with tears.", "ears", "eyes"),
            ("Our plain disappeared into the clouds.", "plain", "plane"),
            ("The pilot landed the plain smoothly.", "plain", "plane"),
            ("The train rolled to a full shop.", "shop", "stop"),
            ("The driver announced the next shop.", "shop", "stop"),
            (
                "The diver took a single bath before diving.",
                "bath",
                "breath",
            ),
            ("The runner stopped to regain his bath.", "bath", "breath"),
            ("Please fasten your meat belt.", "meat", "seat"),
            ("I booked an aisle meat.", "meat", "seat"),
            ("I dipped my pan into the ink.", "pan", "pen"),
            ("She borrowed a ballpoint pan.", "pan", "pen"),
            ("The mechanic tested both rear breaks.", "breaks", "brakes"),
            ("The breaks failed on my car.", "breaks", "brakes"),
            (
                "The morning whether report predicts rain.",
                "whether",
                "weather",
            ),
            (
                "Heavy snow and severe whether delayed our flight.",
                "whether",
                "weather",
            ),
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
            "The runway lies on the plain below the mountains.",
            "We camped by the plain near the airport.",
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
            "The baker adopted a rare breed of dog.",
            "She tried to keep the kittens from eating litter in the kitchen.",
            "He slipped a sample of litter inside the envelope.",
            "We received a handwritten litter report.",
            "The cyclist tightened her leather belt.",
            "She found a brass belt buckle.",
            "The display shows which shoes are for sale.",
            "The theater put on two new shows.",
            "I watch shows about leather shoes.",
            "The red light on the right was blinking.",
            "The overhead right speaker was turned off.",
            "Turn on the right reading lamp.",
            "The waiter brought the ball to our table.",
            "The waiter found a ball beneath the table.",
            "The green sea shimmered under the moon.",
            "They served a cup of sea salt.",
            "We drank hot sea water.",
            "A seagull picked up a ripe peach on the beach.",
            "I dropped my peach while walking along the beach.",
            "I put a drop in both ears to soften the wax.",
            "The optometrist adjusted her glasses behind her ears.",
            "The rabbit opened its ears to listen.",
            "The grassy plain was visible from the plane.",
            "The pilot wanted a plain shirt.",
            "I drove to a shop by the bus station.",
            "The bus stopped at the shop.",
            "During her first shift the driver opened the shop.",
            "The driver passed a shop sign.",
            "She drew a long bath.",
            "The swimmer took a hot bath.",
            "The diver enjoyed a deep bubble bath.",
            "The butcher offered me the meat in the window.",
            "We took some meat on the plane.",
            "I signed the note with my pan handle.",
            "She used a pan to draw water from a well.",
            "She filled the pan with water.",
            "The mechanic checked his breaks on the schedule.",
            "The car makes strange noises during commercial breaks.",
            "She wondered whether the forecast had changed.",
            "He asked whether rain was likely that evening.",
            "We discussed whether forecast errors had worsened.",
            "We toasted our friends and saw a rare breed.",
            "The cyclist rang twice. His belt was loose.",
            "The cyclist rang a brass\nbelt.",
            "The rules make it clear whether you qualify.",
            "We named the first litter of puppies after planets.",
            "My mother left her meat on the bus.",
            "My aunt wore her favorite belt with her new shoes.",
            "I found a ball under the table after dinner.",
            "Would you like milk in your sea salt caramel?",
            "She bought a souvenir from the shop at the station.",
            "He watched the cargo truck cross the plain.",
            "We asked the pilot whether it was safe to fly.",
            "I asked a local whether we could stay.",
            "They asked the local whether we could camp.",
            "I asked my sister whether the weather would be nice.",
            "She asked for the ball that the customer had dropped.",
            "They signed a portrait of a woman with a pan.",
            "The artist sketched a pot with a pan next to it.",
            "The pitcher threw the ball that the waiter had brought him.",
            "She drew a chef with a pan.",
            "She asked the waiter for the ball that had rolled under her table.",
        ],
    );
}
