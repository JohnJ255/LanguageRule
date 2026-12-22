use languagerule::{tokenize, Checker, Language, Lexicon};
use std::{collections::HashSet, env, path::Path};

#[test]
fn context_changes_the_selected_readings_but_not_the_dictionary() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let ru = Lexicon::load(Path::new(&root), Language::Russian).unwrap();
    let s = tokenize(&ru, "Они стали петь. Мост из стали.");
    for (idx, lemma) in [(1, "стать"), (6, "сталь")] {
        assert_eq!(s[idx].raw, "стали");
        assert_eq!(s[idx].original_readings(), ru.analyze("стали"));
        assert!(!s[idx].readings.is_empty());
        assert!(s[idx].readings.iter().all(|r| r.lemma == lemma));
    }
    let en = Lexicon::load(Path::new(&root), Language::English).unwrap();
    let s = tokenize(&en, "Dr. Gray can book the rooms. A book costs 2.50.");
    assert_eq!(
        s.iter()
            .filter(|t| t.first)
            .map(|t| t.raw)
            .collect::<Vec<_>>(),
        ["Dr", "A"]
    );
    let books = s.iter().filter(|t| t.raw == "book").collect::<Vec<_>>();
    assert_eq!(books.len(), 2);
    assert!(books[0].readings.iter().any(|r| r.pos == "VB"));
    assert!(books[0].chunks.contains(&"B-VP"));
    assert!(books[1].readings.iter().all(|r| r.pos.starts_with("NN")));
    assert!(books[1].chunks.contains(&"E-NP-singular"));
    let contractions = tokenize(&en, "She's sure we won’t leave.");
    assert_eq!(
        contractions
            .iter()
            .map(|t| t.lower.as_str())
            .collect::<Vec<_>>(),
        ["she", "'s", "sure", "we", "wo", "n't", "leave", "."]
    );
    assert_eq!(contractions[5].raw, "n’t");
    assert_eq!(contractions[5].readings[0].lemma, "not");
    let units = tokenize(&en, "The rooms are tiny. An are measures area.");
    assert_eq!(units[2].readings[0].pos, "VBP");
    assert_eq!(units[6].readings[0].pos, "NN");
    assert_eq!(units[2].original_readings(), units[6].original_readings());
}

fn experimental(xml: &str) -> Checker {
    Checker::from_text(include_str!("packs/xx/lexicon.tsv"), xml).unwrap()
}

#[test]
fn xml_paths_preserve_repetitions_skips_anchors_and_exact_markup() {
    let checker = experimental(
        r#"<rules><category id="STYLE" name="Demo">
        <rule id="ROUTE"><pattern>
          <token postag="SENT_START|PCT" postag_regexp="yes"/>
          <marker><token min="2" max="3">la</token>
          <token skip="-1">de<exception scope="next">no</exception></token>
          <token>fin</token></marker></pattern>
          <message>Use <suggestion>\2 <match no="3" include_skipped="all"/> stop</suggestion>.</message>
        </rule>
        <rule id="COPY"><pattern><token>foo</token><token><match no="0"/>s</token></pattern><message>Echo</message></rule>
        <rule id="TEXT"><regexp mark="2">(xy) (z+)</regexp><message>Replace <suggestion>\2\1</suggestion>.</message></rule>
        <rule id="BAD"><pattern><token>bad</token></pattern><message suppress_misspelled="yes"><suggestion>zzz</suggestion></message></rule>
        <rule id="GOOD"><pattern><token>ok</token></pattern><message suppress_misspelled="yes"><suggestion>lumoi</suggestion></message></rule>
    </category></rules>"#,
    );
    let run = |text| {
        checker
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap()
    };
    for text in [
        "la de fin",
        "la la de no fin",
        "la la de x. fin",
        "more la la de fin",
        "bad",
        "foo foo",
    ] {
        assert!(run(text).is_empty(), "{text}")
    }
    let hits = run("🙂. la la la de un  dos fin. foo foos. xy zzz. ok.");
    assert_eq!(
        hits.iter().map(|m| m.rule.id.as_str()).collect::<Vec<_>>(),
        ["ROUTE", "COPY", "TEXT", "GOOD"]
    );
    assert_eq!((hits[0].offset, hits[0].length), (4, 23));
    assert_eq!(hits[0].replacements[0].value, "la la la de un  dos stop");
    assert_eq!(hits[2].replacements[0].value, "zzzxy");
    assert_eq!(hits[2].length, 3);
}

#[test]
fn a_next_exception_respects_the_far_endpoint_of_a_gap() {
    let c = experimental(
        r#"<rules><category id="TEST" name="Example">
        <rule id="STOP"><pattern>
          <token skip="3">alpha<exception scope="next">stop</exception></token>
          <token regexp="yes">stop|fin</token>
        </pattern><message>Matched</message></rule>
    </category></rules>"#,
    );
    for text in [
        "alpha stop",
        "alpha xx stop",
        "alpha xx yy stop fin",
        "alpha xx yy zz stop",
        "alpha xx. fin",
    ] {
        assert!(
            c.check(text, &HashSet::new(), &HashSet::new())
                .unwrap()
                .is_empty(),
            "{text}"
        );
    }
    for text in ["alpha fin", "alpha one fin stop", "alpha xx yy zz fin"] {
        assert_eq!(
            c.check(text, &HashSet::new(), &HashSet::new())
                .unwrap()
                .len(),
            1,
            "{text}"
        );
    }
}

#[test]
fn unification_checks_the_whole_feature_tuple_and_respects_ignore() {
    let checker = experimental(
        r#"<rules>
        <unification feature="number">
            <equivalence type="sg"><token postag="N:SG"/></equivalence>
            <equivalence type="pl"><token postag="N:PL"/></equivalence>
        </unification>
        <category id="GRAMMAR" name="Demo">
        <rule id="AGR"><pattern><unify negate="yes"><feature id="number"/>
        <token postag="N:.*" postag_regexp="yes"/>
        <unify-ignore><token>and</token></unify-ignore>
        <marker><token postag="N:.*" postag_regexp="yes"/></marker>
        </unify></pattern><message>Agreement</message></rule>
        </category></rules>"#,
    );
    let hits = checker
        .check(
            "lumo and lumo. lumoi and lumoi. lumo and lumoi.",
            &HashSet::new(),
            &HashSet::new(),
        )
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].length, 5);
}

#[test]
fn rule_packs_correct_prose_without_erasing_valid_dialogue() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&root);
    let packs = languagerule::Packs::load(root, &root.join("languages"), None, false).unwrap();
    for (lang, id, bad, good, expected) in [
        (
            "ru",
            "LR_RU_VSE_RAVNO",
            "Он всё-равно уснул.",
            "Он всё равно уснул.",
            "всё равно",
        ),
        (
            "ru",
            "LR_RU_TEM_NE_MENEE",
            "Те мне менее, сегодня холодно.",
            "«Те мне менее, сегодня» — странная фраза.",
            "Тем не менее",
        ),
        (
            "ru",
            "Unify_PADJ_NN_case",
            "Моему отношение изменилось.",
            "Моё отношение изменилось.",
            "Моё отношение",
        ),
        (
            "ru",
            "DATE_WEEKDAY1",
            "Во вторник, 1 января 2024 года.",
            "В понедельник, 1 января 2024 года.",
            "",
        ),
        (
            "ru",
            "LR_UNPAIRED_DELIMITER",
            "Она сказала: «Уже утро.",
            "Она сказала: «Уже утро».",
            "",
        ),
        (
            "en",
            "LR_UNPAIRED_DELIMITER",
            "He saw [the key).",
            "He saw [the key].",
            "",
        ),
        (
            "en",
            "ORDINAL_NUMBER_SUFFIX",
            "My 12nd visit.",
            "My 12th visit.",
            "12th",
        ),
        (
            "en",
            "EN_A_VS_AN",
            "A FBI agent arrived.",
            "An FBI agent arrived.",
            "An",
        ),
        (
            "en",
            "EN_A_VS_AN",
            "An uniform fell.",
            "A uniform fell.",
            "A",
        ),
        (
            "en",
            "EN_DATE_WEEKDAY",
            "Tuesday, 1 January 2024.",
            "Monday, 1 January 2024.",
            "",
        ),
        (
            "en",
            "EN_DATE_WEEKDAY",
            "Sunday, 2024-01-01.",
            "Monday, 2024-01-01.",
            "Monday, 2024-01-01",
        ),
        (
            "en",
            "DID_BASEFORM",
            "They didn’t went there.",
            "They didn't go there.",
            "go",
        ),
        (
            "en",
            "SINGULAR_AGREEMENT_SENT_START",
            "The kitten are here.",
            "Your shirt button is loose.",
            "is",
        ),
    ] {
        let checker = packs.by_code(lang).unwrap().checker.as_ref().unwrap();
        let check = |s| checker.check(s, &HashSet::new(), &HashSet::new()).unwrap();
        let results = check(bad);
        let hit = results
            .iter()
            .find(|h| h.rule.id == id)
            .unwrap_or_else(|| panic!("{bad}: {results:?}"));
        assert!(
            expected.is_empty() || hit.replacements.iter().any(|r| r.value == expected),
            "{hit:?}"
        );
        assert!(check(good).iter().all(|h| h.rule.id != id), "{good}");
    }
    for (code, sample) in [
        ("ru", "— Вы вернулись? — спросил он. — Да, — сказал я."),
        (
            "en",
            "He walked home. The quiet street was empty. A pale moon hung over the trees.",
        ),
        (
            "en",
            "She's sure we won’t leave. They don't want to stay. He doesn't know.",
        ),
    ] {
        let hits = packs
            .by_code(code)
            .unwrap()
            .checker
            .as_ref()
            .unwrap()
            .check(sample, &HashSet::new(), &HashSet::new())
            .unwrap();
        assert!(hits.is_empty(), "{sample}: {hits:?}");
    }
}
