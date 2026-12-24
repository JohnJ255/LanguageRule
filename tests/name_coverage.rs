use languagerule::{Checker, Language, Lexicon};
use std::{path::Path, sync::Arc};

#[test]
fn phrase_components_need_their_own_context_and_preserve_real_letter_edits() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let data = Path::new(&root);
    for lang in [Language::English, Language::Russian] {
        let checker = Checker::load(data, Arc::new(Lexicon::load(data, lang).unwrap())).unwrap();
        let (clean, errors): (&[&str], &[(&str, &str)]) = if lang == Language::English {
            (
                &[
                    "We welcomed Dilma Rousseff.",
                    "The Shiba Inu ran away.",
                    "She spoke with Judit.",
                    "She met Ioana.",
                    "Martino carried the parcel.",
                    "We spent the winter in Bashkortostan.",
                    "He was born in Elvarand.",
                    "They settled in Eldravora.",
                    "The institute is located in Darovenna.",
                    "This is near Norvenell National Park.",
                    "They reached the Vardolan State Forest.",
                    "Velmoranda is the largest coastal city here.",
                    "Miroslav’s friend has arrived.",
                    "We read Miroslav's article.",
                    "Yumi carried a box.",
                    "She called Yumi.",
                    "They live in Sasayama.",
                    "We walked through Chrea National Park.",
                    "We visited Annaba, Algeria.",
                    "I have a ticket for a flight from Boston to Eldravora.",
                ],
                &[
                    ("🙂 They invited Jduith.", "Jduith"),
                    ("The institute is located in Lnodon.", "Lnodon"),
                    ("We reached the Michigann State Forest.", "Michigann"),
                    ("A park in Spian.", "Spian"),
                    ("They wrote in Elvarand.", "Elvarand"),
                    ("The Norvenell National Anthem played.", "Norvenell"),
                    ("The Norvenell Regional Plan failed.", "Norvenell"),
                    ("The institute is located in\nDarovenna.", "Darovenna"),
                    ("The Shiba Inu ran yestreday.", "yestreday"),
                    ("🙂 I read about Judit.", "Judit"),
                    ("We stopped in Bаshkortostan.", "Bаshkortostan"), // Cyrillic а
                    ("Mirosalv’s friend has arrived.", "Mirosalv’s"),
                    ("We read Mirosllav's article.", "Mirosllav's"),
                    ("She called Yuim.", "Yuim"),
                    ("We read about Yumi.", "Yumi"),
                    ("They live in Lnodon.", "Lnodon"),
                    ("We reached the Lnodon National Park.", "Lnodon"),
                    ("They visited Sidneyy, Australia.", "Sidneyy"),
                    ("They live in\nSasayama.", "Sasayama"),
                    ("I sent a note from Boston to Eldravora.", "Eldravora"),
                ],
            )
        } else {
            (
                &[
                    "Порт расположен в Меривоне.",
                    "В Шарилане есть гостиница.",
                    "Норивелла — крупнейший портовый город страны.",
                    "Кэндзи Миядзава пришёл домой.",
                    "Мы обсуждали книги Кэндзи Миядзавы.",
                    "Её заинтересовал опрос Gallup.",
                    "Программа работает в Linux.",
                    "Нажмите клавишу Ctrl.",
                    "Эта версия ОС Windows устарела.",
                    "Я Танака, ваш переводчик.",
                    "Заменгоф — врач.",
                    "Я был в Сидзуоке.",
                    "В Сидзуоке произошло землетрясение.",
                    "Мы гостили в Фукуоке.",
                    "В Таразе есть театр.",
                    "Мы спорили о Кёнигсберге.",
                    "Город назывался Кёнигсбергом.",
                    "Письмо из Кёнигсберга пришло вчера.",
                    "Господин Сато поклонился.",
                    "Мы разговаривали с мистером Бернсом.",
                    "Кейко прочла статью.",
                    "К нам пришёл господин Коидзуми.",
                    "Она похожа на Обаму.",
                    "Они обсуждали закон Мёрфи.",
                    "Мы играли в Pokémon Go.",
                    "Объясните происхождение имени Mary.",
                    "Как переводится слово «spielen»?",
                    "Немецкий глагол «lernen» означает «учиться».",
                    "Как перевести слово \"studieren\"?",
                    "Урок посвящён языку C++.",
                    "Язык C# знаком программисту.",
                ],
                &[
                    ("🙂 Город расположен в Мосвке.", "Мосвке"),
                    ("В Мосве есть гостиница.", "Мосве"),
                    ("В Шарилане\nесть гостиница.", "Шарилане"),
                    ("Это слово Меривоне.", "Меривоне"),
                    ("Норивелла — крупнейший городской музей.", "Норивелла"),
                    ("Здесь написано Кэндзи.", "Кэндзи"),
                    ("🙂 Программа работает в Linxu.", "Linxu"),
                    ("Нажмите клавишу Ctrll.", "Ctrll"),
                    ("Я Танакаа, ваш переводчик.", "Танакаа"),
                    ("Здесь написано Заменгоф.", "Заменгоф"),
                    ("Я Пушкни, ваш переводчик.", "Пушкни"),
                    ("Это слово Фукуоке.", "Фукуоке"),
                    ("Я был в Фукукоке.", "Фукукоке"),
                    ("Она бывала в Фукуокке.", "Фукуокке"),
                    ("Он был в Фукуоек.", "Фукуоек"),
                    ("Мы гостили в Фукуке.", "Фукуке"),
                    ("Мы гостили в Мосвке.", "Мосвке"),
                    ("В Мосве произошло землетрясение.", "Мосве"),
                    ("Они приехали из Кёнигсбрега.", "Кёнигсбрега"),
                    ("Мы читали о Кенигсбёрге.", "Кенигсбёрге"),
                    ("Они приехали из Кёнигсбергаа.", "Кёнигсбергаа"),
                    ("Кейок прочла книгу.", "Кейок"),
                    ("Господин Стао улыбнулся.", "Стао"),
                    ("Господин Сатоо ответил.", "Сатоо"),
                    ("Она похожа на Обмау.", "Обмау"),
                    ("Она написала «spielen».", "spielen"),
                    ("Проверьте слово «Linxu».", "Linxu"),
                    ("Немецкий глагол\n«lernen» упомянут.", "lernen"),
                    ("Программа C потеряла файл.", "C"),
                    ("Они написали имя Mаry.", "Mаry"), // Cyrillic а
                    ("Как перевести слово «lernen»? Я напишу lernen.", "lernen"),
                ],
            )
        };
        let alerts = |s: &str| {
            checker
                .check(s, &Default::default(), &Default::default())
                .unwrap()
                .into_iter()
                .filter(|m| {
                    m.rule.id.starts_with("MORFOLOGIK_RULE_") || m.rule.id == "Latin_letters"
                })
                .map(|m| (m.offset, m.length))
                .collect::<Vec<_>>()
        };
        for &s in clean {
            let found = alerts(s);
            assert_eq!(found, [], "{s}");
        }
        for &(s, word) in errors {
            let (prefix, _) = s.rsplit_once(word).unwrap();
            assert_eq!(
                alerts(s),
                [(prefix.encode_utf16().count(), word.encode_utf16().count())],
                "{s}"
            );
        }
        if lang == Language::English {
            // Exact gazetteer phrases have priority over a component
            // alert. The local exception must not hide either swap.
            for park in ["Yoseimte National Park", "Yosmeite National Park"] {
                let prefix = "We reached the ";
                let text = format!("{prefix}{park}.");
                let hits = checker
                    .check(&text, &Default::default(), &Default::default())
                    .unwrap();
                assert_eq!(hits.len(), 1, "{text}: {hits:?}");
                assert_eq!(hits[0].rule.id, "EN_MULTITOKEN_SPELLING_THREE");
                assert_eq!((hits[0].offset, hits[0].length), (prefix.len(), park.len()));
                assert_eq!(hits[0].replacements[0].value, "Yosemite National Park");
            }
        }
    }
}
