use languagerule::{Checker, Language, Lexicon};
use std::{collections::HashSet, path::Path, sync::Arc};

#[test]
fn entity_spans_need_evidence_and_only_link_supported_mentions_in_one_request() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let data = Path::new(&root);
    for lang in [Language::English, Language::Russian] {
        let engine = Checker::load(data, Arc::new(Lexicon::load(data, lang).unwrap())).unwrap();
        let (clean, alerts): (&[&str], &[(&str, &str)]) = if lang == Language::English {
            (
                &[
                    "The Duchess Velmora wrote back.",
                    "Captain Norvandar Acewick returned. Acewick smiled.",
                    "They camped near Lake Ormella.",
                    "We sold shares in Kelvonar Holdings.",
                    "They installed the Velvonar driver.",
                    "Captain Norvandar left. We spoke to Norvandar.",
                    "Norvandar smiled. Captain Norvandar returned.",
                    "We spoke to Kelvonar. Kelvonar nodded.",
                    "I called Norvandar. Norvandar sighed.",
                    "I spoke with Delvona. Delvona returned.",
                ],
                &[
                    ("Acewick smiled.", "Acewick"),
                    ("We saw Kelvonar.", "Kelvonar"),
                    ("Captain Smiith left.", "Smiith"),
                    ("They crossed Lake Michigann.", "Michigann"),
                    ("The Microsoftt driver failed.", "Microsoftt"),
                    ("Captain Norvandar answered Norvandar.", "Norvandar"),
                    ("🙂 Captain Norvandar trcaed a path.", "trcaed"),
                    (
                        "🙂 I spoke to Kelvonar. Kelvonar tripped yestreday.",
                        "yestreday",
                    ),
                    (
                        "We spoke to Kelvonar. Kelvonar nodded. I wrote Kelvonar.",
                        "Kelvonar",
                    ),
                ],
            )
        } else {
            (
                &[
                    "Граф Ларвент приехал к обеду.",
                    "Баронесса Тальвира вернулась.",
                    "Князь Норвалис Келвонар вернулся. Келвонар улыбнулся.",
                    "С перевала Орвеш мы увидели реку.",
                    "Фирма «Келвонар» закрылась.",
                    "Мы сохранили файл в Kelvonar.",
                    "Фирма «Келвонар» закрылась. Я слышал о Келвонар.",
                    "Келвонар улыбнулся. Князь Келвонар вернулся.",
                    "Келвонар улыбнулся. Я слышал о Келвонар.",
                    "Норвалис пришёл. Вчера Норвалис уехал.",
                    "Мы приплыли в Ланверис. Ланверис казался заброшенным.",
                    "Кельнар открыл дверь. У окна Кельнар заметил письмо.",
                    "Вчера Элвика первой заметила следы. Элвика тихо позвала брата.",
                    "Брельт первым услышал звон. Вскоре Брельт вернулся.",
                    "Савенни улыбнулась. Брат обнял Савенни.",
                    "Капитан позвал Миртело. Миртело весь вечер писал.",
                    "Капитан поручил Лейвиро задание. Лейвиро первым вышел из зала.",
                    "Рунвэ ушла. Дирижёр выделил Рунвэ время.",
                    "Нимсари зажгла фонарь. Из темноты навстречу Нимсари шагнул незнакомец.",
                ],
                &[
                    ("Келвонар улыбнулся.", "Келвонар"),
                    ("Мы говорили о Келвонар.", "Келвонар"),
                    ("Барон Пушкн вернулся.", "Пушкн"),
                    ("Мы приехали в город Ворнеж.", "Ворнеж"),
                    ("Мы говорили о Kelvonar.", "Kelvonar"),
                    ("Граф Келвонар написал Келвонар.", "Келвонар"),
                    ("🙂 Князь Келвонар вернулся вчира.", "вчира"),
                    ("🙂 Я слышал о Келвонар. Келвонар вернулся вчира.", "вчира"),
                    ("Кельнар открыл дверь.", "Кельнар"),
                    ("Савенни улыбнулась.", "Савенни"),
                    (
                        "Лейвиро улыбнулся. Капитан поручил Лейвиро задание. Я написал Лейвиро.",
                        "Лейвиро",
                    ),
                    (
                        "Элвика улыбнулась. Потом Элвика кивнула. Я написал Элвика.",
                        "Элвика",
                    ),
                    (
                        "🙂 Брельт первым услышал звон. Вчера Брельт вернулся домоой.",
                        "домоой",
                    ),
                    (
                        "Я слышал о Келвонар. Келвонар кивнул. Я написал Келвонар.",
                        "Келвонар",
                    ),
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
        for &(text, word) in alerts {
            let prefix = text.rsplit_once(word).unwrap().0;
            assert_eq!(
                spelling(text),
                [(prefix.encode_utf16().count(), word.encode_utf16().count())],
                "{text}"
            );
        }
        let (code, predicate, repeat): (&str, &str, &[(&str, &str)]) = if lang == Language::English
        {
            (
                "en",
                "smiled",
                &[
                    ("Captain Smiith left. Smiith smiled.", "Smiith"),
                    ("Norvandar smiled. Norvandar nodded.", "Norvandar"),
                    ("I spoke to Norvandar. We heard of Norvandar.", "Norvandar"),
                    ("I called Norvandar and Norvandar smiled.", "Norvandar"),
                ],
            )
        } else {
            (
                "ru",
                "улыбнулся",
                &[
                    ("Князь Пушкн уехал. Пушкн вернулся.", "Пушкн"),
                    ("Келвонар улыбнулся. Келвонар кивнул.", "Келвонар"),
                    ("Я слышал о Келвонар. Мы говорили о Келвонар.", "Келвонар"),
                    ("Келвонар улыбнулся и спросил о Келвонар.", "Келвонар"),
                    ("Кельнар ушёл. Кельнар вернулся.", "Кельнар"),
                    ("Вчера Кельнар ушёл. Сегодня Кельнар ушёл.", "Кельнар"),
                    ("Элвика открыла дверь. Вчера Элвика вернулся.", "Элвика"),
                    ("Я слышал о Брельт. Брельт вернулся.", "Брельт"),
                    ("Вчера Алексанрд кивнул. Алексанрд ушёл.", "Алексанрд"),
                    ("Маринаа позвонила. Вечером Маринаа вернулась.", "Маринаа"),
                    ("Светлна улыбнулась. Ночью Светлна уехала.", "Светлна"),
                    ("Девошка подошла. Затем Девошка кивнула.", "Девошка"),
                    ("Никито улыбнулся. Брат обнял Никито.", "Никито"),
                    ("Тальвени улыбнулся. Брат обнял Тальвени.", "Тальвени"),
                    ("Андреюу улыбнулся. Брат обнял Андреюу.", "Андреюу"),
                    ("Савенни улыбнулась. Брат обнял\nСавенни.", "Савенни"),
                    ("Брат обнял Савенни. Сестра позвала Савенни.", "Савенни"),
                    ("Савенни улыбнулась, а брат обнял Савенни.", "Савенни"),
                ],
            )
        };
        let check_both = |text: &str, word: &str| {
            let both = text
                .match_indices(word)
                .map(|(i, w)| (text[..i].encode_utf16().count(), w.encode_utf16().count()))
                .collect::<Vec<_>>();
            assert_eq!(both.len(), 2);
            assert_eq!(spelling(text), both, "{text}");
        };
        for &(text, word) in repeat {
            check_both(text, word);
        }
        // Even a repeated typo in the subject slot must remain visible.
        for line in include_str!("casing.tsv").lines() {
            let Some((language, marked)) = line.split_once('\t') else {
                continue;
            };
            if code != language {
                continue;
            }
            let (left, tail) = marked.split_once('[').unwrap();
            let (word, tail) = tail.split_once('|').unwrap();
            let (_, right) = tail.split_once(']').unwrap();
            check_both(&format!("{left}{word}{right} {word} {predicate}."), word);
        }
    }
}
