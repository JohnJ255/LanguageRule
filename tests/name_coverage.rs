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
                ],
            )
        };
        let alerts = |s: &str| {
            checker
                .check(s, &Default::default(), &Default::default())
                .unwrap()
                .into_iter()
                .filter(|m| m.rule.id.starts_with("MORFOLOGIK_RULE_"))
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
    }
}
