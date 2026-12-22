use languagerule::{Checker, Language, Lexicon};
use std::{collections::HashSet, path::Path, sync::Arc};

#[test]
fn names_need_a_local_anchor_and_cannot_hide_a_close_correction() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    for lang in [Language::English, Language::Russian] {
        let data = Path::new(&root);
        let engine = Checker::load(data, Arc::new(Lexicon::load(data, lang).unwrap())).unwrap();
        let (clean, errors): (&[&str], &[(&str, &str)]) = if lang == Language::English {
            (
                &[
                    "Miles Renshaw wrote a book.",
                    "Dr. Renshaw arrived.",
                    "Ms. Calenbrook called yesterday.",
                    "We crossed Lake Thalorien.",
                    "We met in the village of Oakendell.",
                    "They sailed across Ashverne Bay.",
                    "The QVTX module needs the OpenMeridian driver.",
                ],
                &[
                    ("🙂 Miles Renshaw signed it Renshaw.", "Renshaw"),
                    ("Dr. Renshaw trcaed the route.", "trcaed"),
                    ("Kate Wenshaw arrived.", "Wenshaw"),
                    ("Dr. Smiith wrote a letter.", "Smiith"),
                    ("They visited Lake Michigann.", "Michigann"),
                    ("We visited a lake. Thalorien was next.", "Thalorien"),
                    ("The children met in Oakendell.", "Oakendell"),
                    ("We listened to QVTX.", "QVTX"),
                    ("A module. QVTX stopped.", "QVTX"),
                    ("We use OpenMeridian.", "OpenMeridian"),
                    ("The Microsoftt driver failed.", "Microsoftt"),
                ],
            )
        } else {
            (
                &[
                    "Мы встретили профессора Арвенталя.",
                    "Доктор Фарвенталь вернулся домой.",
                    "Мы жили в деревне Дивнолесье.",
                    "Из города Ярнобережска приехал мастер.",
                    "Река Снеголесье замёрзла.",
                    "Модулем ШДРЗ можно пользоваться.",
                    "Протокол ЖДШГ работает.",
                ],
                &[
                    ("🙂 Доктор Фарвенталь написал Фарвенталь.", "Фарвенталь"),
                    ("Мы видели профессора Арвенталя вчира.", "вчира"),
                    ("Профессор Пушкн вернулся.", "Пушкн"),
                    ("Это город Ворнеж.", "Ворнеж"),
                    (
                        "Мы покинули город. Дивнолесье осталось позади.",
                        "Дивнолесье",
                    ),
                    ("Это слово Дивнолесье.", "Дивнолесье"),
                    ("Это ШДРЗ.", "ШДРЗ"),
                    ("Это протокол. ЖДШГ работает.", "ЖДШГ"),
                    ("Модуль РАБОТАЕТТ.", "РАБОТАЕТТ"),
                ],
            )
        };
        let spelling = |text: &str| {
            engine
                .check(text, &HashSet::new(), &HashSet::new())
                .unwrap()
                .into_iter()
                .filter(|m| m.rule.id.starts_with("MORFOLOGIK_RULE_"))
                .map(|m| (m.offset, m.length))
                .collect::<Vec<_>>()
        };
        for &text in clean {
            assert_eq!(spelling(text), [], "{text}");
        }
        for &(text, error) in errors {
            let (before, _) = text.rsplit_once(error).unwrap();
            assert_eq!(
                spelling(text),
                [(before.encode_utf16().count(), error.encode_utf16().count())],
                "{text}"
            );
        }
    }
}
