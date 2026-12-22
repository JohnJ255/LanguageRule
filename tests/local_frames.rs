use languagerule::{Checker, Language, Lexicon};
use std::{collections::HashSet, path::Path, sync::Arc};

fn engine(lang: Language) -> Checker {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&root);
    Checker::load(root, Arc::new(Lexicon::load(root, lang).unwrap())).unwrap()
}

fn spelling(checker: &Checker, sentence: &str, expected: &[&str]) -> Vec<Vec<String>> {
    let suggestions: Vec<Vec<String>> = checker
        .check(sentence, &HashSet::new(), &HashSet::new())
        .unwrap()
        .into_iter()
        .filter(|m| m.rule.id.starts_with("MORFOLOGIK_RULE_"))
        .map(|m| m.replacements.into_iter().map(|r| r.value).collect())
        .collect();
    assert_eq!(
        suggestions
            .iter()
            .map(|v| v[0].as_str())
            .collect::<Vec<_>>(),
        expected,
        "{sentence}: {suggestions:?}"
    );
    suggestions
}

fn grammar(checker: &Checker, id: &str, before: &str, target: &str) {
    let run = |text: &str, disabled| checker.check(text, &disabled, &HashSet::new()).unwrap();
    let results = run(before, HashSet::new());
    let m = results
        .iter()
        .find(|m| m.rule.id == id)
        .unwrap_or_else(|| panic!("{before}: {results:?}"));
    let mut source: Vec<_> = before.encode_utf16().collect();
    source.splice(
        m.offset..m.offset + m.length,
        m.replacements[0].value.encode_utf16(),
    );
    assert_eq!(String::from_utf16(&source).unwrap(), target);
    assert!(
        !run(target, HashSet::new()).iter().any(|m| m.rule.id == id),
        "{target}"
    );
    assert!(!run(before, HashSet::from([id]))
        .iter()
        .any(|m| m.rule.id == id));
}

#[test]
fn russian_suggestions_follow_each_subject_and_keep_alternatives() {
    let ru = engine(Language::Russian);
    let mut options = spelling(
        &ru,
        "Он устла ждать. Она устла ждать.",
        &["устал", "устала"],
    );
    for v in &mut options {
        v.sort();
    }
    assert_eq!(options[0], options[1]);
    spelling(&ru, "Мы заказли билеты.", &["заказали"]);
    spelling(&ru, "Девочка заказла портрет.", &["заказала"]);
    let comma = "LR_RU_CLAUSE_COMMA";
    for (bad, good) in [
        (
            "Я остался дома потому что заболел.",
            "Я остался дома, потому что заболел.",
        ),
        (
            "Мы хотим чтобы дети приехали.",
            "Мы хотим, чтобы дети приехали.",
        ),
        (
            "Он приехал чтобы мы поговорили.",
            "Он приехал, чтобы мы поговорили.",
        ),
    ] {
        grammar(&ru, comma, bad, good);
    }
    grammar(
        &ru,
        "LR_RU_OCCUPATION_CASE",
        "Он работает инженер.",
        "Он работает инженером.",
    );
    grammar(
        &ru,
        "LR_RU_OCCUPATION_CASE",
        "Она стала врач.",
        "Она стала врачом.",
    );
    for text in [
        "Здесь работает врач.",
        "Я врач.",
        "Я работаю неделю.",
        "Он не то чтобы устал.",
        "Мы уехали не потому, что испугались.",
        "Мы пришли, чтобы не опоздать.",
        "Мы уехали именно потому что испугались.",
    ] {
        let matches = ru.check(text, &HashSet::new(), &HashSet::new()).unwrap();
        assert!(
            !matches.iter().any(|m| matches!(
                m.rule.id.as_str(),
                "LR_RU_CLAUSE_COMMA" | "LR_RU_OCCUPATION_CASE"
            )),
            "{text}: {matches:?}"
        );
    }
}

#[test]
fn english_predicates_and_complements_need_a_local_frame() {
    let en = engine(Language::English);
    spelling(&en, "This smlles like coffee.", &["smells"]);
    spelling(&en, "She smlles with joy.", &["smiles"]);
    spelling(&en, "We bought some cffoee.", &["coffee"]);
    spelling(&en, "They cn swim.", &["can"]);
    spelling(&en, "I opend the box.", &["opened"]);
    let order = "LR_EN_EMBEDDED_ORDER";
    grammar(
        &en,
        "LR_EN_PARTITIVE_SET",
        "It is one of my favorite game in town.",
        "It is one of my favorite games in town.",
    );
    grammar(
        &en,
        "HAVE_PART_AGREEMENT",
        "I have live here for two years.",
        "I have lived here for two years.",
    );
    for good in [
        "We have live music here for lunch.",
        "I have work here for you.",
        "I have lived here since May.",
    ] {
        assert!(
            !en.check(good, &HashSet::new(), &HashSet::new())
                .unwrap()
                .iter()
                .any(|m| m.rule.id == "HAVE_PART_AGREEMENT"),
            "{good}"
        );
    }
    grammar(
        &en,
        "LR_EN_PARTITIVE_SET",
        "It is one of the reason why I left.",
        "It is one of the reasons why I left.",
    );
    grammar(
        &en,
        "LR_EN_PARTITIVE_SET",
        "This is one of the most popular game in town.",
        "This is one of the most popular games in town.",
    );
    grammar(
        &en,
        order,
        "🙂 I wonder where are they.",
        "🙂 I wonder where they are.",
    );
    grammar(
        &en,
        order,
        "I don't know what is it.",
        "I don't know what it is.",
    );
    grammar(
        &en,
        "LR_EN_CAUSATIVE_BASE",
        "She made him to leave.",
        "She made him leave.",
    );
    grammar(
        &en,
        "LR_EN_PARTITIVE_SET",
        "He is one of the best player in town.",
        "He is one of the best players in town.",
    );
    grammar(
        &en,
        "LR_EN_PARTITIVE_SET",
        "This is one of my favorite book.",
        "This is one of my favorite books.",
    );
    for text in [
        "She was made to stay.",
        "They made a plan to leave.",
        "Who is she?",
        "He asked: “Where is he?”",
        "This is one of the school teams.",
        "She is one of my best friends.",
        "He is one of the staff.",
        "He is one of the family.",
        "It is one of my favorite game shows.",
        "She has one of my sheep.",
    ] {
        let matches = en.check(text, &HashSet::new(), &HashSet::new()).unwrap();
        assert!(
            !matches.iter().any(|m| matches!(
                m.rule.id.as_str(),
                "LR_EN_EMBEDDED_ORDER" | "LR_EN_CAUSATIVE_BASE" | "LR_EN_PARTITIVE_SET"
            )),
            "{text}: {matches:?}"
        );
    }
}
