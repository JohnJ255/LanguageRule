use languagerule::{Checker, Language, Lexicon};
use std::{path::Path, sync::Arc};

#[test]
fn geographic_complements_are_local_and_never_overrule_close_spellings() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let data = Path::new(&root);
    for lang in [Language::English, Language::Russian] {
        let engine = Checker::load(data, Arc::new(Lexicon::load(data, lang).unwrap())).unwrap();
        let (clean, errors): (&[&str], &[(&str, &str)]) = if lang == Language::English {
            (
                &[
                    "They sailed along the coast of Norvendale.",
                    "They hiked north of Marivona.",
                    "The capital of Eldovira is tiny.",
                    "They returned to the port of Elovandar.",
                    "They camped near Helvoran Canyon.",
                    "They crossed the Arvandor Peninsula.",
                    "Zemvella, a small town in Spain, has a port.",
                    "Merivora is an ancient city in the north.",
                    "The Merivora volcano was quiet.",
                    "We flew to Marivona.",
                    "They booked a flight to Kerulava.",
                ],
                &[
                    ("🙂 The coast of Spian was sunny.", "Spian"),
                    ("We saw the summit of Everst.", "Everst"),
                    ("They reached the shores of Michigann.", "Michigann"),
                    ("The price of Norvendale rose.", "Norvendale"),
                    (
                        "Zemvella, a small company in Spain, has a port.",
                        "Zemvella",
                    ),
                    ("Zemvella is a small\ntown.", "Zemvella"),
                    ("Lnodon is a large city.", "Lnodon"),
                    ("We flew from Spian.", "Spian"),
                    ("I wrote to Kerulava.", "Kerulava"),
                    ("The coast of\nNorvendale was quiet.", "Norvendale"),
                    (
                        "They saw the coast of Norvendale and wrote Norvendale.",
                        "Norvendale",
                    ),
                    ("They hiked north of Mаrivona.", "Mаrivona"), // Cyrillic а
                ],
            )
        } else {
            (
                &[
                    "На берегу Ормеллы лежал снег.",
                    "К северу от Тельвариса стоял дом.",
                    "Мы жили в провинции Тельварис.",
                    "Они пересекли пролив Наревель.",
                    "Мы увидели каньон Хелмарис.",
                    "Ярнобережск — небольшой город у реки.",
                    "Кельвирис — это город у реки.",
                    "Они вылетели в Ярнобережск.",
                    "Мы нашли месторождение Кельвирис.",
                    "У реки построен аэропорт Кельвирис.",
                ],
                &[
                    ("🙂 Мы пересекли реку Воглу.", "Воглу"),
                    ("Это город Ворнеж.", "Ворнеж"),
                    ("Ворнеж — крупный город.", "Ворнеж"),
                    ("Они вылетели в Мосвку.", "Мосвку"),
                    ("Ярнобережск — небольшой магазин.", "Ярнобережск"),
                    ("Мы увидели каньон. Хелмарис молчал.", "Хелмарис"),
                    ("Мы жили в провинции\nТельварис.", "Тельварис"),
                    ("Это слово Хелмарис.", "Хелмарис"),
                    ("На плакате написано Наревель.", "Наревель"),
                    ("Они пересекли пролив Нaревель.", "Нaревель"), // Latin a
                ],
            )
        };
        let spelling = |text: &str| {
            engine
                .check(text, &Default::default(), &Default::default())
                .unwrap()
                .into_iter()
                .filter(|h| {
                    h.rule.id.starts_with("MORFOLOGIK_RULE_") || h.rule.id == "Latin_letters"
                })
                .map(|h| (h.offset, h.length, h.rule.id))
                .collect::<Vec<_>>()
        };
        for &s in clean {
            assert!(spelling(s).is_empty(), "{s}: {:?}", spelling(s));
        }
        for &(s, word) in errors {
            let (prefix, _) = s.rsplit_once(word).unwrap();
            let rule = if lang == Language::English {
                "MORFOLOGIK_RULE_EN_US"
            } else if word.chars().any(|c| c.is_ascii_alphabetic()) {
                "Latin_letters"
            } else {
                "MORFOLOGIK_RULE_RU_RU"
            };
            assert_eq!(
                spelling(s),
                [(
                    prefix.encode_utf16().count(),
                    word.encode_utf16().count(),
                    rule.to_owned()
                )],
                "{s}"
            );
        }
    }
}
