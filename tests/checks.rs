use languagerule::{Checker, Grammar, Language, Lexicon};
use std::{collections::HashSet, path::Path, sync::Arc};

fn checker(language: Language) -> Checker {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&root);
    Checker::load(root, Arc::new(Lexicon::load(root, language).unwrap())).unwrap()
}

#[test]
fn optional_xml_rows_do_not_shadow_regular_rows_or_leak_between_calls() {
    use languagerule::{CheckLevel, YoPolicy};
    let checker = Checker::from_text("test\ttest\tNN\n", r#"<rules><category id="X" name="X">
        <rulegroup id="SAME">
            <rule tags="extra,picky"><pattern><token>test</token></pattern><message>optional</message></rule>
            <rule><pattern><token>test</token></pattern><message>regular</message></rule>
        </rulegroup>
        <rulegroup id="GROUP" tags="picky">
            <rule><pattern><token>value</token></pattern><message>extra</message></rule>
        </rulegroup>
        <rule id="OFF" tags="picky" default="off"><pattern><token>off</token></pattern><message>off</message></rule>
    </category></rules>"#).unwrap();
    for (level, expected) in [
        (CheckLevel::Default, vec!["regular"]),
        (CheckLevel::Picky, vec!["optional", "extra"]),
        (CheckLevel::Default, vec!["regular"]),
    ] {
        let results = checker
            .check_with_options(
                "test value off",
                &HashSet::new(),
                &HashSet::new(),
                YoPolicy::Optional,
                level,
            )
            .unwrap();
        assert_eq!(
            results
                .iter()
                .map(|h| h.message.as_str())
                .collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn xml_context_exclusions_and_inflection_are_not_spelling() {
    let mut engine = checker(Language::English);
    engine.grammar=Grammar::parse(r#"<rules><category id="STYLE" name="Style">
        <rulegroup id="DEMO">
          <antipattern><token>not</token><token>two</token><token>child</token></antipattern>
          <rule><pattern><token regexp="yes">two|three</token><marker>
          <token postag="NN">child<exception scope="next">actors</exception></token>
          </marker></pattern>
          <message>After \1 try <suggestion><match no="2" postag="NNS"/></suggestion>.</message></rule>
        </rulegroup>
        <rule id="UNSUPPORTED"><antipattern><token chunk="B-NP"/></antipattern>
          <pattern><token>child</token></pattern><message>Never emit</message></rule>
        <rule id="OFF" default="off"><pattern><token>child</token></pattern><message>Off</message></rule>
        </category></rules>"#).unwrap();
    let coverage = &engine.grammar.coverage;
    assert_eq!(
        (
            coverage.compiled,
            coverage.off,
            coverage.unsupported["chunk"]
        ),
        (1, 1, 1)
    );
    let check = |text| {
        engine
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap()
    };
    for text in ["Not two child.", "Two child actors.", "A child."] {
        assert!(!check(text).iter().any(|m| m.rule.id == "DEMO"));
    }
    let matches = check("🙂 Two child.");
    let hit = matches.iter().find(|m| m.rule.id == "DEMO").unwrap();
    assert_eq!((hit.offset, hit.length), (7, 5));
    assert_eq!(hit.replacements[0].value, "children");
    assert_eq!(hit.message, "After Two try “children”.");
    assert!(engine
        .check("Two child.", &HashSet::from(["DEMO"]), &HashSet::new())
        .unwrap()
        .iter()
        .all(|m| m.rule.id != "DEMO"));
}

#[test]
fn coverage_and_user_exceptions_are_scoped() {
    for (lang, total, word, typo) in [
        (Language::Russian, 892, "дерево", "деревво"),
        (Language::English, 5545, "garden", "gardden"),
    ] {
        let engine = checker(lang);
        let c = &engine.grammar.coverage;
        assert_eq!(c.total, total);
        assert_eq!(c.total, c.off + c.compiled + c.exclusions.len());
        assert_eq!(c.unsupported.values().sum::<usize>(), c.exclusions.len());
        let disabled = HashSet::from(["MissingYO"]);
        let text = format!("🙂 {word}  {typo}.");
        let spelling = |personal| {
            engine
                .check(&text, &disabled, &personal)
                .unwrap()
                .into_iter()
                .filter(|m| m.rule.id.starts_with("MORFOLOGIK"))
                .collect::<Vec<_>>()
        };
        assert!(spelling(HashSet::from([typo.to_owned()])).is_empty());
        let hits = spelling(HashSet::new());
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].offset, 5 + word.encode_utf16().count());
        assert!(engine
            .check(&"🙂".repeat(10001), &disabled, &HashSet::new())
            .is_err());
    }
}

#[test]
fn punctuation_spacing_preserves_layout_filenames_and_deliberate_ellipses() {
    let id = "LR_SPACE_BEFORE_PUNCTUATION";
    for (lang, samples) in [
        (
            Language::Russian,
            ["🙂 Всё кончилось . Уже поздно.", "Кто там  ?", "Посмотри !"],
        ),
        (
            Language::English,
            [
                "🙂 The door closed . Then we waited.",
                "What now  ?",
                "Wait !",
            ],
        ),
    ] {
        let engine = checker(lang);
        let run = |text: &str, disabled| engine.check(text, &disabled, &HashSet::new()).unwrap();
        for (text, marked) in samples.into_iter().zip([" .", "  ?", " !"]) {
            let (start, end) = text.split_once(marked).unwrap();
            let hits = run(text, HashSet::new());
            let hit = hits
                .iter()
                .find(|m| m.rule.id == id)
                .unwrap_or_else(|| panic!("{text}: {hits:?}"));
            assert_eq!(
                (hit.offset, hit.length),
                (start.encode_utf16().count(), marked.len())
            );
            let replacement = &hit.replacements[0].value;
            assert_eq!(replacement, marked.trim_start());
            for (s, disabled) in [
                (format!("{start}{replacement}{end}"), HashSet::new()),
                (text.to_owned(), HashSet::from([id])),
            ] {
                assert!(run(&s, disabled).iter().all(|m| m.rule.id != id), "{s}");
            }
        }
        for text in [
            "Wait . . .",
            "Тихо ...",
            "File .txt",
            "Тема\n. . .",
            "Level .5",
            "Stop :)",
        ] {
            assert!(
                run(text, HashSet::new()).iter().all(|m| m.rule.id != id),
                "{text}"
            );
        }
    }
}

#[test]
fn repeated_openings_require_successive_sentences_in_one_paragraph() {
    let engine = checker(Language::English);
    let count = |text| {
        engine
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap()
            .into_iter()
            .filter(|m| m.rule.id == "ENGLISH_WORD_REPEAT_BEGINNING_RULE")
            .count()
    };
    assert_eq!(
        count("They arrived. They laughed. They left. They returned."),
        2
    );
    assert_eq!(
        count("They arrived. We laughed. They left. They returned."),
        0
    );
    assert_eq!(count("They arrived. They laughed.\n\nThey left."), 0);
}
