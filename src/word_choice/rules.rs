//! Independently written, directional collocation cues for the optional hint.
//! A short cue must be specific to the intended sense; for ambiguous words
//! prefer a longer phrase, agreement of both neighbours, or silence.

use super::{frames::*, links::*, Rule};
mod english;
mod russian;

// Threshold is a minimum number of matched context words, not a frequency.
// The last argument is a disjunction of individual counter-cues.
const fn pair(
    source: &'static str,
    target: &'static str,
    threshold: u8,
    left: &'static str,
    right: &'static str,
    veto: &'static str,
) -> Rule {
    Rule {
        source,
        target,
        threshold,
        left,
        right,
        veto,
        require_both: !left.is_empty() && !right.is_empty(),
        frames: &[],
        links: &[],
    }
}

// Only when a long cue is already conclusive in isolation. By default,
// extra words on one side cannot replace a missing cue on the other.
const fn either(rule: Rule) -> Rule {
    Rule {
        require_both: false,
        ..rule
    }
}

// Reuse a sense class under different governors, but not its case.
const BROTH: &str = "куриный|рыбный|овощной|гороховый|грибной|томатный|фасолевый|луковый|капустный|картофельный|молочный|рисовый|чечевичный|мясной";
const SERVING: &str = "тарелка|миска|порция|кастрюля|чашка|пиала|половник";
const WIDE: Slot = word("широко|шире|пошире");
const OPEN: Slot = verb("открыть|открывать|раскрыть|раскрывать|разинуть");
const COAT: Slot = adj(
    "рыжий|пушистый|полосатый|усатый|чёрный|белый|серый|пятнистый",
    ":Masc:Nom",
);
const PET: Slot =
    verb("мурлыкать|замурлыкать|урчать|заурчать|мяукать|мяукнуть|замяукать|мурчать|зашипеть");
const BUILD: Slot = verb("строить|построить|возвести|возводить|выстроить|отстроить|соорудить");
const FLOORS: Slot =
    inanimate("одноэтажный|двухэтажный|трёхэтажный|четырёхэтажный|пятиэтажный|многоэтажный");
const MATERIAL: Slot =
    inanimate("кирпичный|каменный|панельный|блочный|деревянный|бревенчатый|каркасный");

pub(super) const RU: &[Rule] = &[
    // What is being put on one's head matters. A folder can actually be a
    // shield against the rain. Don't infer clothing from "на голову" alone.
    pair("папку", "шапку", 2,
        "голову тёплую|голову теплую|надел тёплую|надела тёплую|надел теплую|надела теплую|натянул вязаную|натянула вязаную|надел меховую|надела меховую",
        "", "дождь|дождя|дождём|дождем|ливня|ливень|снега|спасаясь|укрыться|бумагами|документами|картонную|картонный|бумага|документ|чертёж|файл|архив|договор|рисунок|доклад|укрытие")
        .with(&[frame(&[
            verb("надеть|надевать|натянуть|натягивать|снять|снимать|нахлобучить"),
            word("свою|его|её|ее|мою|твою|старую|новую|любимую").opt(),
            adj("шерстяной|пуховый|меховой|вязаный|тёплый|зимний|норковый", ":Fem:V"),
        ], &[]), frame(&[
            verb("натянуть|натягивать|надвинуть|надвигать|нахлобучить"),
            word("свою|мою|его|её|ее|твою|новую|старую").opt(),
        ], &[word("на|по"), word("самые").opt(), word("уши|брови|глаза")])])
        .linked(russian::HAT),
    pair("сук", "суп", 2,
        "сварил куриный|сварила куриный|сварили куриный|варила овощной|приготовили грибной|ел гороховый|наваристый рыбный|густой томатный",
        "", "ветка|дерево|дерева|лесу|срубил|пилил|пилить|собак|щенков")
        .with(&[frame(&[
            verb("сварить|варить|приготовить|готовить|подать|подавать|съесть|есть|разогреть|налить"),
            inanimate("густой|наваристый|вкусный|горячий|холодный|острый|ароматный|домашний").opt(),
            inanimate(BROTH),
        ], &[]), frame(&[
            verb("снять|снимать|убрать|убирать|сдвинуть|сдвигать"),
            inanimate("горячий|готовый|густой|кипящий").opt(), inanimate(BROTH),
        ], &[word("с"), word("огня|плиты|конфорки|печи")])])
        .linked(russian::SOUP),
    pair("сука", "супа", 2,
        "съел тарелку|съела тарелку|съели тарелку|налил тарелку|налила тарелку|полную миску|порцию горячего|кастрюлю куриного|кастрюлю овощного|две тарелки",
        "", "собака|пёс|пес|щенки|щенков|лает|залаяла|убежала|сожрала|уронила|дерева|ветки|ветка")
        .with(&[frame(&[
            noun(SERVING),
            adj("густой|горячий|наваристый|вкусный", ":Masc:R").opt(),
            adj(BROTH, ":Masc:R"),
        ], &[])])
        .linked(russian::PARTITIVE),
    pair("кот", "рот", 2,
        "широко открыть|откройте широко|широко открыл|широко открыла|шире открой|раскрыл широко",
        "", "кошка|кота|котёнок|котенок|котик|мяукнул|усатый|домашний|рыжий|сапогах|пасть|рот|глаза|глаз|глазки|дверь|окно")
        .with(&[frame(&[WIDE, OPEN], &[]), frame(&[OPEN, WIDE], &[])])
        .linked(russian::MOUTH),
    pair("шкалы", "скалы", 2,
        "о прибрежные|о гранитные|о подводные|на отвесные|на прибрежные|взобрались на|взбираться на",
        "", "значения|измерений|показания|разметки|измерительные|прибора|прибор|измерение|разметка|деление|стрелка|метка|значение|логарифмический|линейный")
        .with(&[frame(&[
            verb("подниматься|возвышаться|выситься|нависать|нависнуть|вздыматься|торчать"),
            adj("гранитный|отвесный|прибрежный|базальтовый|известняковый|неприступный|обрывистый", ":PL:Nom"),
        ], &[]), frame(&[
            noun("подножие|вершина|уступ|основание|поверхность|край|склон|трещина|расщелина"),
            adj("гранитный|отвесный|прибрежный|базальтовый|известняковый|неприступный|обрывистый", ":Fem:R"),
        ], &[])])
        .linked(russian::ROCKS),
    either(pair("код", "кот", 2,
        "сидел чёрный|сидел черный|мурлыкал рыжий|спал пушистый|забрался рыжий|бежал полосатый|мяукнул чёрный|мяукнул черный",
        "громко замурлыкал|тихо мяукнул|ловил мышей",
        "исходный|программный|программы|ошибки|языке|шифр|секретный|доступа"))
        .with(&[
            frame(&[COAT], &[PET]), frame(&[PET, COAT], &[]),
            frame(&[COAT], &[verb("свернуться|сворачиваться|сжаться|скрутиться"), word("клубком|калачиком")]),
        ])
        .linked(russian::CAT),
    // Colour is legitimate by itself after яркий, and свет after приятный.
    pair("цвет", "свет", 2,
        "горел яркий|зажёгся яркий|зажегся яркий|включили верхний|включил верхний|включила верхний|зажечь верхний|погас верхний|зажгли электрический",
        "", "краски|краска|цвета|палитре|полотне|картине|художник|платья|волос|ткани|палитра|полотно|картина|дисплей|экран|монитор|проектор|телевизор|платье|ткань|изображение|стена|обои|оттенок|шерсть|фон|экранный|видео|пиксель|индикатор")
        .with(&[frame(&[
            word("в|на"), word("прихожей|кухне|гостиной|кабинете|спальне|ванной|подъезде|комнате|коридоре|окне|доме|зале|подвале|лифте|офисе|мастерской|квартире"),
            word("вдруг|внезапно|снова|наконец|неожиданно").opt(),
            verb("зажечься|загореться|включиться|погаснуть|потухнуть|выключиться"),
        ], &[])])
        .linked(russian::LIGHT),
    pair("свет", "цвет", 2,
        "рубашки приятный|платья красивый|рубашки красивый|ткани необычный|платья необычный|краски насыщенный",
        "",
        "лампы|солнца|окна|свечи|мерцал|падал|лунный|сиял")
        .with(&[frame(&[
            verb("выкрасить|перекрасить|покрасить|окрасить|окрашивать|красить"),
            ACC_OBJECT,
            word("в"), word("другой|такой|тот|новый|любой|какой|этот|один"), word("же").opt(),
        ], &[])]),
    pair("цвета", "света", 2,
        "пробился луч|пробивался луч|проник луч|блеснул луч|мелькнул луч",
        "", "золота|серебра|морской|крови|заката|янтаря|неба|солнца|краски|радуги|оттенка|красного|зелёного|зеленого|синего|жёлтого|желтого|розового|белого|чёрного|черного|спелой|свежей")
        .with(&[frame(&[noun("луч|лучик|поток|пучок"), adj("солнечный|лунный|дневной|электрический", ":Masc:R")], &[])]),
    pair("хлева", "хлеба", 2,
        "маслом кусок|отрезал ломтик|отрезала ломтик|съел кусок|съела кусочек|ломтик ржаного|буханку свежего|ломоть чёрного|ломоть черного",
        "", "коров|скота|деревянного|крыши|крыша|стены|сарая|коровника")
        .with(&[frame(&[
            noun("кусок|кусочек|ломоть|ломтик|ломоток|буханка|горбушка|корка|крошка"),
            adj("свежий|чёрствый|тёплый|горячий|домашний", ":Masc:R").opt(),
            adj("ржаной|пшеничный|цельнозерновой|белый|чёрный|свежий|чёрствый", ":Masc:R"),
        ], &[])])
        .linked(russian::BREAD),
    pair("балет", "билет", 3,
        "обратный|проездной|электронный|входной|льготный|детский",
        "на поезд|на самолёт|на самолет|на автобус|на рейс|на электричку",
        "спектакль|танец|театр|произведение|постановку|поставил|сцену|постановка|сцена|труппа|балерина|опера|либретто|хореограф|билет|хореография|танцевальный")
        .with(&[frame(&[
            noun("кондуктор|контролёр|контролер|проводник|кассир|шофёр|водитель"),
            verb("проколоть|пробить|проверить|проверять|прокомпостировать|надорвать|погасить|выдать|отсканировать"),
            word("мой|наш|твой|свой|его|её|ее|ваш|их").opt(),
            inanimate("проездной|электронный|льготный|обратный|единый"),
        ], &[])])
        .linked(russian::TICKET),
    pair("дуб", "зуб", 1,
        "болит|разболелся|ноет|заныл",
        "", "дерево|вековой|ветви|ствол|дубы|леса|корни|лесу|роще|заболел|сад|парк|ветка|ветвь|роща|ветер|древесина|доска|лес|гроза|буря|упасть|упал|упало")
        .with(&[frame(&[
            verb("зашататься|шататься|прорезаться|выпасть|болеть|ныть|разболеться"),
            word("первый|последний|один|ещё|еще").opt(),
            adj("молочный|коренной", ":Masc:Nom"),
        ], &[])])
        .linked(russian::TOOTHACHE),
    pair("том", "дом", 3,
        "строили новый|построил новый|построили новый|построила новый|построили|строить|построить|возвели|возвести|двухэтажный|загородный|жилой",
        "из кирпича|из кирпичей|из брёвен|из бревен|из дерева|с мансардой|с гаражом|на участке",
        "страниц|книга|книгу|библиотеке|издания|сочинений|романа|писатель|читатель|издание|страница|библиотека|роман|диск|раздел|резервный|сервер")
        .with(&[
            frame(&[BUILD, FLOORS, MATERIAL], &[]), frame(&[BUILD, MATERIAL, FLOORS], &[]),
            frame(&[
                word("наш|ваш|их|мой|этот|тот|соседний|первый|второй|последний|старый"),
                inanimate("жилой|аварийный|многоэтажный|ветхий|панельный|деревянный|кирпичный"),
            ], &[word("скоро|уже|вчера|завтра|наконец").opt(), verb("снести|сносить|расселить|расселять|отстроить|достроить|перестроить")]),
        ])
        .linked(russian::BUILDING),
    pair("часа", "чая", 2,
        "чашку горячего|чашка горячего|чайник крепкого|кружку крепкого|чашечку зелёного|чашечку зеленого|стакан горячего|глоток горячего|кружка горячего",
        "", "времени|пика|ночи|дня|утра")
        .with(&[frame(&[
            noun("чашка|чашечка|кружка|стакан|чайник|глоток|пиала|ложка|пачка|пакетик"),
            adj("горячий|крепкий|душистый|ароматный", ":Masc:R").opt(),
            adj("чёрный|зелёный|травяной|горячий|крепкий|холодный|индийский|цейлонский|китайский|жасминовый|ромашковый|мятный|имбирный|малиновый|облепиховый|липовый|красный|фруктовый|листовой", ":Masc:R"),
        ], &[])])
        .linked(russian::TEA),
    pair("граф", "град", 2,
        "пошёл сильный|пошел сильный|пошёл крупный|пошел крупный|посыпался крупный|падал крупный|выпал крупный",
        "", "графа|вершин|рёбер|ребер|ориентированный|теории|графиня|графиней|титул|замок"),
    pair("шутку", "щётку", 2,
        "новую зубную|свою зубную|мягкую зубную|электрическую зубную|старую зубную|купить зубную|взял зубную|взяла зубную",
        "", "рассказал|рассказала|анекдот|пошутить|услышал|услышала|придумал|придумала|смешную")
        .with(&[frame(&[
            verb("покупать|купить|взять|брать|забыть|потерять|захватить|заменить|сменить|промыть|выбросить"),
            word("мою|твою|свою|новую|старую|детскую").opt(), adj("зубной", ":Fem:V"),
        ], &[]), frame(&[
            verb("выдавить|выдавливать|нанести|наносить|положить|класть"),
            word("на"), word("свою|мою|новую|мягкую").opt(), adj("зубной", ":Fem:V"),
        ], &[
            word("немного|каплю|горошину|чуть-чуть").opt(),
            word("мятной|зубной|детской|мятную|зубную|детскую").opt(), noun("паста|гель|порошок"),
        ])])
        .linked(russian::BRUSHING),

    // Lexical contrasts with a selective noun or verb as governor.
    pair("компания", "кампания", 1,
        "предвыборная|избирательная|посевная|агитационная|прививочная",
        "", "фирма|сотрудников|друзей|основана|организация")
        .linked(russian::CAMPAIGN),
    pair("кампания", "компания", 1,
        "страховая|авиастроительная|судоходная|нефтедобывающая|телекоммуникационная",
        "", "продвижения|против|борьбы|рекламная|маркетинговая|избирательная"),
    pair("представить", "предоставить", 1, "",
        "отсрочку|рассрочку|беспроцентный кредит|оплачиваемый отпуск|доступ к|мне отпуск|ему отпуск|ей отпуск",
        "мысленно|вообразить|себе|трудно|сложно|невозможно|попробуйте|легко|предлагаю"),
    pair("предоставиться", "представиться", 2,
        "позвольте мне|разрешите мне|разрешите сначала|вежливо попросил|вежливо попросила",
        "", "возможность|шанс|случай"),
    pair("эффектный", "эффективный", 2, "",
        "метод лечения|способ лечения|способ профилактики|метод профилактики|способ обезболивания",
        "зрелищный|зрелищем|выглядит|показать|выглядел"),
    pair("косный", "костный", 1, "",
        "перелом|скелет|бульон|трансплантат",
        "взглядах|мышление|консервативный|мировоззрение|ум"),
    pair("костное", "косное", 1, "", "мышление|мировоззрение|общество|сознание",
        "кости|скелет|ткань|строение|мозг"),
    pair("искусный", "искусственный", 2, "",
        "спутник земли|спутник планеты|клапан сердца",
        "мастер|инженер|врач|человек"),
    pair("обед", "обет", 1, "", "молчания|безбрачия|целомудрия|послушания|бедности",
        "ужин|завтрак|кафе|ресторане|ресторан"),
    pair("обет", "обед", 2,
        "приготовила вкусный|сварила вкусный|съел весь|готовил праздничный|приготовили праздничный|съели весь|приготовлен горячий",
        "", "монах|монахиня|клятву|церкви|монастыре"),
    pair("бал", "балл", 1, "проходной|средний|суммарный|дополнительный|зачётный|зачетный",
        "", "танцевальный|маскарад|танцы|дворце|школьный|карнавальный|танец|дворец|костюмированный|выпускной|зал|праздник|королевский")
        .with(&[frame(&[
            verb("снять|снимать|вычесть|вычитать|отнять|отнимать|сбавить|засчитать|начислить|начислять|прибавить"),
            word("мне|ему|ей|вам|тебе|нам|им").opt(), word("ровно|ещё|еще|всего|только").opt(),
            word("один|целый|лишний|штрафной|бонусный"),
        ], &[])])
        .linked(russian::POINT),
    pair("балл", "бал", 1, "выпускной|костюмированный|благотворительный|королевский|новогодний",
        "", "экзамен|экзамене|оценка|оценку|соревновании|итоговый"),
    pair("лис", "лес", 2, "густой хвойный|густой сосновый|густой еловый|через хвойный|через сосновый",
        "", "рыжий|хитрый|бежал|крался|шкура|лисят|лисьи"),
    pair("лесу", "лису", 2, "увидел рыжую|поймал рыжую|видела хитрую|заметила рыжую|спугнул рыжую",
        "", "леску|леска|удочку|рыбак"),
    pair("лук", "луг", 2, "заливной зелёный|заливной зеленый|на заливной|через заливной|огромный заливной",
        "", "чеснок|зелень|стрелы|репчатый|нарезать|овощи"),
    pair("луг", "лук", 1, "репчатый|мелко нарезанный|мелко нарезал|мелко нарезала|нашинковал|нашинковала|маринованный",
        "", "заливной|цветущий|речкой|поляна|скошенный")
        .linked(russian::ONION),
    pair("враг", "врач", 1, "лечащий|участковый|вызванный на дом",
        "", "неприятель|противник|боя|смертельный|коварный|самый|злейший|заклятый"),
    either(pair("полк", "волк", 2, "голодный серый|одинокий серый|завыл серый",
        "выл на луну|оскалил клыки|завыл на луну",
        "солдат|солдаты|дивизия|полковник|батальон|шёл|маршировал|конницы|пехоты|армия|кавалерия|пехота|штандарт|флаг|рота|взвод|бой|армейский|кавалерийский|полковой|командир|лагерь|оборона|парад|военный|отряд|офицер|гарнизон|сражение"))
        .with(&[
            frame(&[adj("серый|голодный|матёрый|одинокий|старый|белый", ":Masc:Nom")],
                &[verb("нести|тащить|держать|зажать"), word("в"), word("зубах|пасти")]),
            frame(&[adj("серый|голодный|матёрый|одинокий|старый|белый", ":Masc:Nom")],
                &[verb("оскалить|скалить|показать|обнажить"), word("острые|длинные|белые").opt(), noun("клык")]),
        ])
        .linked(russian::WOLF),
    pair("точка", "почка", 1, "пересаженная|трансплантированная",
        "", "координат|отрезка|прямой|плоскости|графика|оси|экрана|входа|выхода|опоры|зрения"),
    pair("почки", "точки", 3, "с моей|с его|с её|с ее|с этой|с научной|с экономической|с юридической",
        "зрения", "органа|тела|пересадка|трансплантация"),
    pair("кровь", "бровь", 2, "приподнял левую|поднял правую|приподняла правую|удивлённо поднял|удивленно поднял|приподнял правую",
        "", "сдал|текла|донор|крови|давление"),
    pair("мука", "рука", 2, "онемела правая|онемела левая|болела правая|болела левая|дрожала правая|дрожала левая",
        "", "пшеничная|ржаная|тесто|пекарь"),
    pair("соль", "боль", 3, "резкая|острая|ноющая|сильная|внезапная",
        "в груди|в животе|в спине|в голове|в плече|в колене",
        "морская|поваренная|ложка|пищевая|попала|кристаллы"),
    pair("печатку", "перчатку", 2, "снял левую|сняла правую|надел правую|надела левую|натянул вторую|натянула вторую",
        "", "пальца|палец|перстень|кольцо|печать|золотую"),
];

const OWN: Slot = word("my|your|his|her|its|our|their");
const DET: Slot = word("a|an|the|this|that|my|your|his|her|its|our|their");
const OBJECT: Slot = word("me|you|him|her|us|them");
const OF: Slot = word("of");
const DRINK: Slot = noun("cup|pot|mug|kettle|glass|flask|pitcher|teapot|sip");
const LEAVES: Slot =
    word("black|green|herbal|chamomile|mint|iced|oolong|jasmine|earl-grey|peppermint");
const BAKED: Slot =
    word("sourdough|rye|wholemeal|wholegrain|wheat|toasted|crusty|garlic|banana|corn|multigrain");
const VEHICLE: Slot = noun("bus|train|truck|car|taxi|van|vehicle|bicycle|bike|motorcycle|tram");
const DECELERATION: Slot =
    word("gentle|smooth|abrupt|sudden|gradual|complete|screeching|grinding|shuddering");

pub(super) const EN: &[Rule] = &[
    // Limit opportunities for legitimate technical terms, literal objects
    // and uncommon but valid descriptions to be read as typing errors.
    pair("breed", "bread", 2,
        "slice of|loaf of|slices of|loaves of|crumbs of|piece of toasted|freshly baked|baked a loaf",
        "", "dog|dogs|cat|cats|horse|horses|cattle|chicken|chickens|rabbit|rabbits|traits|breeds|standard|genetic|breeding|registry")
        .with(&[frame(&[noun("slice|piece|loaf|crumb|chunk|heel|hunk"), OF, BAKED], &[])])
        .linked(english::BREAD),
    pair("litter", "letter", 4,
        "mailed the|mailed a|posted a|posted the|sent a|sent the|sealed the|enclosed the",
        "in a stamped|in an envelope|in the envelope|to my friend|to the editor|by registered mail|in the post",
        "cat|cats|kitty|kittens|sample|samples|garbage|trash|waste|rubbish|puppies|pet|soil|plastic|beach|kitten|puppy|animal|recycling|debris|scrap")
        .with(&[frame(&[
            verb("tuck|slip|slide|enclose|seal|fold|insert"), DET,
        ], &[
            word("back|carefully").opt(), word("in|into|inside"), DET,
            word("stamped|sealed|addressed|original").opt(), noun("envelope"),
        ]), frame(&[
            noun("envelope|mailbox|postbox|mailbag"), verb("contain|hold|include|enclose"), DET,
            word("short|long|brief|personal|unsigned").opt(), word("handwritten|typewritten|typed|signed|sealed"),
        ], &[]), frame(&[
            verb("receive|mail|send|write|read|post|address|open|forward"), DET,
            word("handwritten|typewritten|typed|signed"),
        ], &[word("from|to"), DET])])
        .linked(english::LETTER),
    pair("belt", "bell", 2,
        "church|school|alarm|door|dinner|brass|tower",
        "ringing|ring|rang|rings|chimed|toll|tolled|tolling",
        "buckle|leather|seat|waist|conveyor|strap|factory|safety")
        .linked(english::BELL),
    pair("shows", "shoes", 3,
        "laces on my|laces on his|laces on her|laces on the|laces of my|laces of his|laces of her|laces of the|tied my running|tied his running|laced up my|laced up his|laced up her",
        "", "television|tv|series|concerts|episodes|stage|season|broadcast|concert|episode|network|stream|drama|performer")
        .with(&[frame(&[
            noun("sole|lace|shoelace|insole|heel|toe"), word("on|of|in"), DET,
            word("running|walking|leather|tennis|dancing|dress|hiking").opt(),
        ], &[]), frame(&[
            verb("wipe|scrape|shake|brush|wash|clean|knock|rinse"), DET.opt(),
            noun("mud|dust|dirt|sand|snow|gravel|slush|clay"), word("from|off"), OWN,
            word("running|walking|leather|tennis|dancing|dress|hiking").opt(),
        ], &[]), frame(&[
            verb("tie|untie|lace|polish|shine|clean"), word("up").opt(), OWN,
            word("running|walking|leather|tennis|dancing|dress|hiking|muddy|suede"),
        ], &[])])
        .linked(english::SHOES),
    pair("right", "light", 3,
        "turn off the|turn on the|switch off the|switch on the|turned off the|turned on the|switched off the|switched on the",
        "", "side|road|lane|exit|ramp|path|street|arm|foot|ear|hand|eye|leg|left|indicator|signal|panel|channel|speaker|monitor|engine|motor|track|wing|burner|button|camera|screen|one|to")
        .with(&[frame(&[
            DET, word("thin|bright|faint|narrow|single|golden|pale").opt(), noun("shaft|beam|ray|flash|glimmer|flicker|streak"), OF,
        ], &[]), frame(&[
            word("solar|photovoltaic"), noun("panel|cell|module|array").governor(),
            verb("convert|transform"),
        ], &[word("into"), word("electrical|usable|electric").opt(), noun("electricity|energy|power")])])
        .linked(english::LIGHT),
    pair("ball", "bill", 2,
        "pay the|paid the|pay this|pay my|pay your|settle the|paid my|settled the|unpaid electricity|monthly electricity|monthly phone",
        "", "soccer|game|player|pitch|court|goal|basket|tennis|bat|kick|baseball|rolling|bounced|back|tickets|pool|billiard|billiards|snooker|ping-pong|referee|cue|tournament|bowling")
        .with(&[
            frame(&[verb("pay|settle|receive"), DET, word("electricity|phone|gas|utility|water|medical|hospital|restaurant|hotel")], &[]),
            frame(&[
                word("could|can|may|shall|would"), word("i|we|you"), word("please").opt(),
                verb("have|get|bring|settle|pay|print"), OBJECT.opt(), word("the"),
            ], &[word("for|at"), word("table"), word("number").opt(), TABLE_NUMBER]),
            frame(&[
                noun("waiter|waitress|server|cashier"), verb("bring|hand|present|give"), OBJECT.opt(), DET,
            ], &[word("and|before"), word("i|we|he|she|they"), verb("pay|settle")]),
        ])
        .linked(english::BILL),
    pair("peace", "piece", 3,
        "a|one|another|small|large|single|last|first|little|each|every|final",
        "of cake|of bread|of paper|of cheese|of chocolate|of pie|of toast|of furniture|of advice|of music|of evidence|of equipment|of clothing|of wood",
        "mind|world|war|treaty|harmony|silence")
        .with(&[frame(&[
            word("first|last|final|missing|remaining|single|one|small|little|each|every"),
        ], &[
            OF, DET.opt(), word("jigsaw|chocolate|apple|birthday|wedding|wooden").opt(),
            noun("puzzle|cake|pie|bread|toast|cheese|chocolate|furniture|equipment"),
        ])]),
    pair("sea", "tea", 2,
        "cup of|cups of|pot of|mug of|kettle of|freshly brewed|iced green",
        "", "salt|salts|water|sand|weed|weeds|glass|foam|moss|spray|shells|shell|air|mist|broth|urchin|urchins|food|fish|bass|cucumber|vegetables|kelp|buckthorn|breeze|ice|shore|ocean|otter|otters|lion|lions|turtle|turtles")
        .with(&[
            frame(&[DRINK, OF, word("hot|cold|sweet|strong|weak|fresh").opt(), LEAVES], &[]),
            frame(&[DRINK, OF, word("hot|cold|sweet|strong|weak|fresh").opt(), word("earl|lady"), word("grey|gray")], &[]),
        ])
        .linked(english::TEA),
    pair("peach", "beach", 3,
        "walk along the|walked along the|walking along the|strolled along the|stroll along the|sunbathing on the|swimming at the|on the sandy|on a sandy|along the sandy|on the rocky",
        "", "trees|tree|grove|fruit|peaches|orchard|garden|plantation|blossom|blossoms|farm|fence|wall|colored|coloured|road|street|path|trail")
        .with(&[frame(&[
            verb("collect|gather|find|hunt|spot|build|make"), word("some|many|little").opt(),
            noun("shell|seashell|sandcastle|driftwood|starfish"), word("on|along|at|from"), DET,
        ], &[])])
        .linked(english::BEACH),
    pair("ears", "eyes", 4,
        "closed her|closed his|closed my|closed their|shut her|shut his|shut my|shut their",
        "and fell asleep|and dozed off|and drifted off|and fell silent",
        "sound|music|noise|noises|loud|listen|listening|hear|hearing|hands|fingers|plugs")
        .with(&[frame(&[
            noun("tear"), verb("well|form|gather|glisten|sparkle|shine|appear|pool|spring"),
            word("up|suddenly").opt(), word("in|to"), OWN,
        ], &[]), frame(&[
            verb("cover|close|shut"), word("one|both"), OF, OWN,
        ], &[
            word("and"), verb("read|identify"), DET,
            word("bottom|top|smallest|lowest|last"), noun("row|line|letter|symbol"),
        ])])
        .linked(english::EYES),
    pair("rite", "write", 3,
        "to|can|will|must|should|could|please|may|would",
        "a letter|a note|a book|a message|a report|an email|a novel|a poem|a story|your name|my name|his name|her name|this down",
        "religious|ritual|rituals|rites|sacred|ceremony|initiation|passage|funeral"),
    // "a deep bath" by itself is not necessarily a mistake.
    pair("bath", "breath", 4,
        "took a deep|take a deep|hold your|held his|held her|held my|caught my|catch my|shortness of",
        "and exhaled|and blew|before speaking|before answering|after running|for ten seconds|for a minute|under water|underwater",
        "soap|bubbles|bathtub|tub|shower|salts|warm|hot|cold|relaxing|bathroom")
        .with(&[frame(&[
            verb("pause|stop|struggle|try|wait|rest"), word("to"), verb("catch|regain|recover"), OWN,
        ], &[]), frame(&[
            verb("hold|catch"), OWN,
        ], &[
            word("until|till|as|while"), word("he|she|i|we|they|you"), word("finally").opt(),
            verb("reach|break|approach"), word("the"), word("surface"),
        ]), frame(&[
            noun("diver|swimmer|freediver|snorkeler"), verb("hold"), OWN,
        ], &[word("underwater|under|until|while|for")])])
        .linked(english::BREATH),
    pair("plain", "plane", 3,
        "for the|booked two|booked our|booked my|bought two|bought our|reserved two|bought the|paid for",
        "tickets|ticket",
        "paper|print|printed|colored|coloured|simple|blank|fancy|design|decorated|ordinary|unmarked|unprinted|text|premium|train|bus|raffle")
        .with(&[frame(&[DET], &[
            verb("circle|approach|leave|overfly|reach|land|depart|fly"), word("at|over|from|above|on|onto").opt(), DET,
            word("long|short|longer|shorter|main|only|nearest|narrow|secondary|international|local|regional|nearby").opt(),
            noun("airport|airfield|runway|airstrip|aerodrome"),
        ])])
        .linked(english::PLANE),
    either(pair("shop", "stop", 3,
        "at the bus|at a bus|to the bus|nearest bus|next bus",
        "waiting for|to catch|to wait",
        "repair|repairs|mechanic|garage|store|depot|selling|bought|tools|workshop|parts|spare|opened|closed|owner"))
        .with(&[
            frame(&[verb("bring|pull|ease"), DET, VEHICLE, word("to"), word("a|an"), DECELERATION], &[]),
            frame(&[VEHICLE, verb("come|roll|glide|grind|screech|slow|slide"), word("to"), word("a|an"), DECELERATION], &[]),
        ])
        .linked(english::HALT),
    pair("meat", "seat", 3,
        "in the front|in the back|on the front|on the back|in the passenger|on the driver|take a window|take an aisle",
        "", "steak|beef|pork|butcher|chicken|cooking|roast|poultry|animal|cuts")
        .with(&[frame(&[
            verb("show|lead|guide|escort|usher|direct"), OBJECT, word("to"), DET,
        ], &[word("in"), DET, word("front|first|second|back|last|third|next"), noun("row")]),
        frame(&[DET, word("assigned|reserved|designated|allocated")],
            &[word("number").opt(), word("is|was"), SEAT_ROW])])
        .linked(english::SEAT),
    pair("pan", "pen", 3,
        "a|my|his|her|your|the|this|that",
        "to sign|to write|to draw|to fill out|to jot down",
        "frying|cook|cooking|kitchen|sauce|oven|oil|skillet|cake|pots|utensils|water|saucepan|dough|baking|stove|metal|copper")
        .with(&[frame(&[
            word("with|using"), DET, POSSESSOR, word("old|new|favorite|favourite").opt(), word("ballpoint|fountain|felt-tip|gel|marker|rollerball"),
        ], &[]), frame(&[
            word("in"), word("red|green|black|blue|purple|permanent|indelible").opt(), word("ink"),
            word("using|with"), DET, word("provided|supplied|enclosed").opt(),
        ], &[]), frame(&[
            verb("sign|write|initial|complete|fill"), word("in|out").opt(), DET,
            noun("form|contract|letter|document|application|agreement|check|cheque|receipt|lease"),
            word("with|using"), DET,
        ], &[])])
        .linked(english::PEN),

    // More than one spelling can be meaningful, especially in fiction.
    pair("bare", "bear", 1, "polar|grizzly|teddy",
        "", "skin|arms|feet|legs|hands|chest|back|face|foot|shoulders|minimum"),
    pair("flower", "flour", 2,
        "cups of|cup of|grams of|pounds of|tablespoons of|sift the|sifted the|all purpose|whole wheat",
        "", "petals|petal|seeds|seed|buds|bud|oil|water|blossoms|extract|powder|arrangements|pots|vases|dried|edible|pollen|heads|tea|plants|stems|garden|gardening"),
    pair("flours", "flowers", 2,
        "bouquet of|bunch of|vase of|picked some wild|freshly cut",
        "", "baking|bakers|baker|wheat|gluten|rye|rice|blend|mix|types"),
    pair("breaks", "brakes", 3,
        "slammed on the|slam on the|hit the emergency|stepped on the|applied the emergency|put on the",
        "", "lunch|coffee|rest|commercial|vacation|spring|summer|work|schedule|day|shift")
        .with(&[frame(&[
            verb("bleed|repair|adjust|replace|check|inspect|test|fix|apply|engage|release|install"),
            DET, POSSESSOR, word("rear|front|new|old").opt(),
            word("hydraulic|disc|disk|drum|emergency|antilock|anti-lock|pneumatic|parking"),
        ], &[])])
        .linked(english::BRAKES),
    either(pair("brake", "break", 3,
        "took a coffee|take a coffee|during my lunch|during our lunch|take a lunch|a short|took a|take a",
        "from work|from school|from studying|from driving",
        "car|truck|bike|pedal|line|fluid|pads|disc|lights|cable|rotor|braking|driver|wheel|bicycle|motorcycle|speed")),
    pair("whether", "weather", 2,
        "the|a|our|local|national", "forecast|forecasts|forecaster|conditions|station|report|balloon|radar|satellite",
        "improve|change|allow|support|data")
        .linked(english::WEATHER),
    pair("weather", "whether", 3,
        "know|knew|wonder|wondered|decide|decided|determine|check|see|asking|asked|sure|depends on",
        "or not", "rain|sun|forecast|storm|good|bad|nice|cold|warm|hot"),
    pair("advise", "advice", 2,
        "piece of|pieces of|for some|need some|gave me some|ask for|asked for|follow my|followed his|followed her|some useful|some good|some helpful|some practical",
        "", "and|please|kindly"),
    pair("advice", "advise", 2,
        "strongly|please|kindly|would|can|could|will|should",
        "you|him|her|me|us|them|against",
        "legal|medical|professional|sound|financial|good|helpful|useful|expert|gave|give|offer|offered"),
    pair("loose", "lose", 2,
        "to|may|might|could|will|would|can|never",
        "weight|interest|consciousness|patience|hope|sleep|sight of|track of|your job|his job|her job|my job|our jobs|the game",
        "belt|plate|plates|dumbbell|weights|lifting|gain|release|arrow|arrows|dogs|cord|rope"),
    pair("steal", "steel", 1, "stainless|galvanized|galvanised|tempered",
        "", "thief|thieves|stole|stolen|robbery|theft"),
    pair("roll", "role", 3,
        "an important|a major|a key|a leading|a crucial|a vital|a central|a significant|a decisive|a supporting",
        "in|during|in the",
        "bread|dough|baked|dice|die|film|reel|camera|paper|toilet|cinnamon|pastry|drum|barrel|sushi"),
    pair("piece", "peace", 1,
        "", "treaty|treaties|negotiations|agreement|keeping mission",
        "paper|wood|chess|music|equipment|art|puzzle|cake|game|sculpture"),
    pair("desert", "dessert", 3,
        "ice cream for|chocolate cake for|apple pie for",
        "", "journey|survival|travel|deserts|hike|trip|camp|plants"),
    pair("dessert", "desert", 1, "sahara|gobi|mojave|kalahari|atacama",
        "", "menu|dish|sweet|sweets|chocolate|cake|ice|cream|served|restaurant|pastry|food|baked|delicious"),
    pair("serial", "cereal", 2,
        "bowl of|bowls of|box of|boxes of|ate my|ate his|ate her|ate some",
        "", "number|numbers|killer|killers|code|codes|port|ports|data|devices|connections|fiction|episodes|television|cables"),
    pair("meet", "meat", 2,
        "raw red|freshly ground|piece of|pieces of|pounds of|pound of|kilos of|slice of|slices of|chunks of|cooked the",
        "", "meeting|greet|event|swim|track|competition|sports|athletes"),
    pair("coarse", "course", 2, "of",
        "not|you can|you may|we can|we will|they can|it is|it was",
        "salt|sand|grain|gravel|fabric|flour|wool|sugar|hair|texture"),
    pair("waist", "waste", 3, "a|complete|total|terrible|huge",
        "of time|of money|of resources|of energy|of effort",
        "body|hips|inch|inches|belt|size|dress|pants|circumference")
        .with(&[frame(&[
            word("to|will|would|can|could|should|never"),
        ], &[
            word("a|another|any|more|much|less|your|my|our"), word("single|precious|more|valuable").opt(),
            noun("minute|second|day|hour|drop|ounce|penny|cent|time|money|energy|water|resource|effort"),
        ])]),
    pair("mussels", "muscles", 1, "abdominal|pectoral|facial|skeletal|gluteal|cardiac|pelvic",
        "", "seafood|shellfish|sea|ocean|river|coast|fish|shells|cooked"),
    pair("muscles", "mussels", 1, "steamed|fried|marinated|freshly steamed",
        "", "sore|body|exercise|workout|legs|arms|cramps|beef|chicken|pork|meat|muscle"),
    pair("patients", "patience", 3, "tried my limited|tried my dwindling",
        "", "hospital|doctor|nurse|clinic|treat|treating|medicine|medical|ward|care|ill|died|death|surgery|bed|beds|disease|surgeon"),
    pair("prophet", "profit", 1, "net|gross|quarterly|operating|taxable|annual",
        "", "religious|religion|holy|biblical|bible|divine|faith|preacher"),
    pair("pour", "poor", 2, "the|very|extremely|rather|too",
        "quality|visibility|performance|health|condition|eyesight|children",
        "water|wine|drink|liquid|glass|milk|juice|concrete|coffee|beer|tap"),
];
