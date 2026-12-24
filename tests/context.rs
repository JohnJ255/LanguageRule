use languagerule::{tokenize, Language, Lexicon, Packs};
use std::{env, path::Path};

#[test]
fn nominal_slots_stay_distinct_from_homonymous_verbs() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    for text in ["Have a rest!", "Have a look, then decide."] {
        let ts = tokenize(&lex, text);
        assert_eq!(ts[0].readings.len(), 1, "{ts:?}");
        assert_eq!(ts[0].readings[0].pos, "VB");
    }
    for text in ["Look to Table B for details.", "Refer to Figure 4."] {
        let ts = tokenize(&lex, text);
        assert!(
            ts[2].readings.iter().any(|r| r.pos.starts_with("NN")),
            "{ts:?}"
        );
        assert!(!ts[2].readings.iter().any(|r| r.pos == "VB"), "{ts:?}");
    }
    for text in [
        "Won't work on this project improve morale?",
        "Will not work in this field require training?",
    ] {
        let ts = tokenize(&lex, text);
        assert!(
            ts[2].readings.iter().any(|r| r.pos.starts_with("NN")),
            "{ts:?}"
        );
        assert!(!ts[2].readings.iter().any(|r| r.pos == "VB"), "{ts:?}");
    }
    for (text, index) in [
        ("Try to figure it out.", 2),
        ("We won't work on your project.", 3),
        ("Will not work on that day.", 2),
    ] {
        let ts = tokenize(&lex, text);
        assert!(ts[index].readings.iter().any(|r| r.pos == "VB"), "{ts:?}");
    }
}

#[test]
fn known_file_suffixes_keep_context_without_merging_sentences() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    for text in [
        "Update report.csv first.",
        "Try login.php now.",
        "See photo.JPG here.",
        "Try artwork.ai next.",
        "Use sketch.eps instead.",
    ] {
        let ts = tokenize(&lex, text);
        assert_eq!(ts[2].raw, ".");
        assert!(!ts[2].last && !ts[3].first, "{ts:?}");
    }
    for text in [
        "We agreed. PDF is fine.",
        "We agreed. AI came next.",
        "We agreed.Next came Ben.",
        "We agreed.\n\nJSON is fine.",
    ] {
        let ts = tokenize(&lex, text);
        assert!(ts[2].last && ts[3].first, "{ts:?}");
    }
}

#[test]
fn english_grouping_requires_a_shared_head_or_two_coordinated_subjects() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    for text in [
        "I assumed that you and I could sing.",
        "She knows that you or I will come.",
    ] {
        let ts = tokenize(&lex, text);
        assert!(ts[2].chunks.contains(&"B-SBAR"), "{text}: {ts:?}");
    }
    let ts = tokenize(&lex, "I found that key and you called.");
    assert!(!ts[2].chunks.contains(&"B-SBAR"));
    let ts = tokenize(&lex, "Several wine and food festivals opened.");
    assert!(
        ts[0].chunks.contains(&"B-NP-plural")
            && ts[2].chunks.contains(&"I-NP-plural")
            && ts[4].chunks.contains(&"E-NP-plural"),
        "{ts:?}"
    );
    let ts = tokenize(&lex, "Many wine and food.");
    assert!(!ts[2].chunks.contains(&"I-NP-plural"));
    for (text, code) in [
        ("Try 'low..high' now.", true),
        ("Try `min..max` now.", true),
        ("Try low..high now.", false),
        ("Try 'one..two` now.", false),
    ] {
        let ts = tokenize(&lex, text);
        assert_eq!(
            ts.iter()
                .any(|t| t.ignore_spelling && t.readings.iter().any(|r| r.pos == "_IS_CODE")),
            code,
            "{text}"
        );
    }
}

#[test]
fn contextual_stems_retain_name_case_without_licensing_unknowns() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    let rules = languagerule::ContextRules::parse(
        r#"<rules><rule id="event">
        <pattern><marker><token regexp="yes">after-.*</token></marker><token postag="NNS"/></pattern>
        <filter class="org.languagetool.rules.en.NoDisambiguationEnglishPartialPosTagFilter" args="no:1 regexp:after-([A-Z]?[a-z]+) postag_regexp:NNP"/>
        <disambig action="ignore_spelling"/></rule></rules>"#,
    ).unwrap();
    let mut ts = tokenize(&lex, "after-London plans and after-table plans.");
    rules.apply(&lex, &mut ts).unwrap();
    assert!(ts[0].ignore_spelling && !ts[3].ignore_spelling, "{ts:?}");
}

#[test]
fn finite_groups_distinguish_inverted_subjects_from_objects_and_names() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    for (text, subject, verb) in [
        ("Can dogs swim?", 1, 2),
        ("Will dogs ever fly?", 1, 3),
        ("How fast can dogs swim?", 3, 4),
    ] {
        let ts = tokenize(&lex, text);
        assert!(ts[subject].chunks.contains(&"E-NP-plural"), "{ts:?}");
        assert!(ts[verb].chunks.contains(&"B-VP"), "{ts:?}");
        assert!(ts[verb].readings.iter().all(|r| r.pos == "VB"));
    }
    let ts = tokenize(&lex, "Will likes fish.");
    assert!(ts[1].readings.iter().any(|r| r.pos == "VBZ"));
    let ts = tokenize(&lex, "They should walks home.");
    assert!(ts[2].readings.iter().any(|r| r.pos == "VBZ"));
    let ts = tokenize(&lex, "I swim and dance often.");
    assert!(ts[2].chunks.contains(&"I-VP") && ts[3].chunks.contains(&"I-VP"));
    let ts = tokenize(&lex, "I eat fruit and drink water.");
    assert!(!ts[3].chunks.contains(&"I-VP"));
    let ts = tokenize(&lex, "They wrote to Bill Norton.");
    assert!(ts[3].readings.iter().all(|r| r.pos == "NNP"), "{ts:?}");
    let ts = tokenize(&lex, "They need to bill us.");
    assert!(ts[3].readings.iter().any(|r| r.pos == "VB"));
    let ts = tokenize(&lex, "I'd like to swim.");
    assert!(ts[2].chunks.contains(&"I-VP"), "{ts:?}");
    let ts = tokenize(&lex, "The sooner, the better.");
    assert!(ts[4].readings.iter().all(|r| r.pos == "JJR"), "{ts:?}");
}

#[test]
fn english_heads_respect_partitives_quantities_and_prepositional_modifiers() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    for text in ["We counted all five.", "She kept all 6 notes."] {
        let ts = tokenize(&lex, text);
        assert!(ts[2].readings.iter().any(|r| r.pos == "DT"), "{ts:?}");
        assert!(ts[2].readings.iter().all(|r| r.pos != "PRP"));
        assert!(ts[2].original_readings().iter().any(|r| r.pos == "PRP"));
    }
    let ts = tokenize(&lex, "They all returned.");
    assert!(ts[1].readings.iter().any(|r| r.pos == "PRP"));
    let ts = tokenize(&lex, "The tallest of the young trees in Norway is here.");
    assert!(ts[1].chunks.contains(&"E-NP-singular"), "{ts:?}");
    assert!(ts[1].readings.iter().any(|r| r.pos == "JJS"));
    assert!(ts[5].chunks.contains(&"E-NP-plural"));
    for text in [
        "A row of the young trees in Norway.",
        "A row of the young plants in bloom.",
    ] {
        let ts = tokenize(&lex, text);
        assert!(ts[5].chunks.contains(&"E-NP-plural"), "{ts:?}");
    }
    for text in ["The tallest tree fell.", "The tallest of\n\nthe trees."] {
        let ts = tokenize(&lex, text);
        assert!(!ts[1].chunks.contains(&"E-NP-singular"), "{ts:?}");
    }
    let ts = tokenize(&lex, "Wildlife in Italian parks.");
    assert!(ts[1].chunks.contains(&"B-PP"), "{ts:?}");
    assert!(ts[2].chunks.contains(&"B-NP-plural"), "{ts:?}");
    assert!(ts[3].chunks.contains(&"E-NP-plural"));
    let ts = tokenize(&lex, "The students in Rome works here.");
    assert!(ts[4].chunks.contains(&"B-VP"), "{ts:?}");
}

#[test]
fn english_object_and_auxiliary_readings_stay_distinct_before_context_rules() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    for text in [
        "They went to Julia’s garage.",
        "That was Julia's old bicycle.",
    ] {
        let ts = tokenize(&lex, text);
        let suffix = ts.iter().find(|w| w.lower == "'s").unwrap();
        assert!(suffix.readings.iter().all(|r| r.pos == "POS"), "{ts:?}");
        assert!(suffix.original_readings().iter().any(|r| r.lemma == "have"));
    }
    for text in [
        "By noon Julia’s seen it.",
        "I think Julia's in town.",
        "By the river, Julia’s right.",
    ] {
        let ts = tokenize(&lex, text);
        let suffix = ts.iter().find(|w| w.lower == "'s").unwrap();
        assert!(suffix.readings.iter().any(|r| r.pos == "VBZ"), "{ts:?}");
    }
    for text in [
        "Could we please start now?",
        "They might as well start now.",
    ] {
        let ts = tokenize(&lex, text);
        let start = ts.iter().position(|t| t.lower == "start").unwrap();
        assert!(
            ts[start - 1].readings.iter().any(|r| r.pos == "RB"),
            "{ts:?}"
        );
        assert!(ts[start].chunks.contains(&"I-VP"), "{ts:?}");
    }
    let ts = tokenize(&lex, "You please everyone.");
    assert!(ts[1].readings.iter().all(|r| r.pos.starts_with("VB")));
    let ts = tokenize(&lex, "Would you please explained this?");
    assert!(
        ts[2].readings.iter().all(|r| r.pos.starts_with("VB")),
        "{ts:?}"
    );
    assert!(ts[3].chunks.contains(&"I-VP"), "{ts:?}");
    for text in [
        "Think of one's borrowed tools.",
        "They care for one’s restored books.",
    ] {
        let ts = tokenize(&lex, text);
        let i = ts.iter().position(|t| t.lower == "'s").unwrap();
        assert!(ts[i].readings.iter().all(|r| r.pos == "POS"), "{ts:?}");
        let modifier = &ts[i + 1];
        assert!(modifier.original_readings().iter().any(|r| r.pos == "VBD"));
        assert!(modifier.readings.iter().any(|r| r.pos == "VBN"));
        assert!(!modifier.readings.iter().any(|r| r.pos == "VBD"));
    }
    let ts = tokenize(&lex, "They arranged it bit by bit.");
    assert!(ts[3].readings.iter().any(|r| r.pos == "NN"), "{ts:?}");
    let ts = tokenize(&lex, "She asked what each earns will cover.");
    assert!(ts[4].readings.iter().any(|r| r.pos == "VBZ"), "{ts:?}");
    let ts = tokenize(&lex, "Choose X or Y.");
    assert!(ts[2].readings.iter().any(|r| r.pos == "CC"));
}

#[test]
fn english_quote_candidates_are_private_to_an_explicit_context_pass() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    let mut ts = tokenize(&lex, "Say \"hello\" near the 9\" monitor.");
    let quotes: Vec<_> = ts
        .iter()
        .enumerate()
        .filter_map(|(i, t)| (t.raw == "\"").then_some(i))
        .collect();
    assert_eq!(quotes.len(), 3);
    let plain = ts[quotes[0]].readings.clone();
    assert!(plain.iter().any(|r| r.pos == "PCT"));
    assert!(plain.iter().all(|r| !matches!(r.pos.as_str(), "''" | "``")));
    let context = languagerule::ContextRules::parse(
        r#"<rules>
       <rule id="open"><pattern><marker><token postag="``"/></marker><token>hello</token></pattern>
        <disambig postag="``"/></rule>
       <rule id="close"><pattern><token>hello</token><marker><token postag="''"/></marker></pattern>
        <disambig postag="''"/></rule>
    </rules>"#,
    )
    .unwrap();
    context.apply(&lex, &mut ts).unwrap();
    for (&i, role) in quotes.iter().zip(["``", "''"]) {
        assert_eq!(ts[i].readings.len(), 1);
        assert_eq!(ts[i].readings[0].pos, role);
        assert_eq!(ts[i].original_readings(), plain);
    }
    assert_eq!(ts[quotes[2]].readings, plain);
    context.apply(&lex, &mut ts).unwrap();
    assert_eq!(ts[quotes[2]].readings, plain);
}

#[test]
fn english_quantifiers_and_complements_respect_closed_groups_and_boundaries() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    for text in ["They all worked quietly.", "Clara all ready has finished."] {
        let tokens = tokenize(&lex, text);
        for t in &tokens[..2] {
            assert!(
                t.chunks.iter().any(|c| c.starts_with("E-NP")),
                "{text}: {tokens:?}"
            );
        }
    }
    for (text, head) in [
        ("All fresh apples fell.", 2),
        ("The three major coastal towns grew.", 4),
        ("The 7 narrow bridges collapsed.", 3),
    ] {
        let tokens = tokenize(&lex, text);
        assert!(
            tokens[0].chunks.contains(&"B-NP-plural"),
            "{text}: {tokens:?}"
        );
        assert!(
            tokens[head].chunks.contains(&"E-NP-plural"),
            "{text}: {tokens:?}"
        );
        assert!(tokens[1..head]
            .iter()
            .all(|t| !t.chunks.iter().any(|c| c.starts_with("E-NP"))));
    }
    let tokens = tokenize(&lex, "The two.\n\nOther towns grew.");
    assert!(!tokens[0].chunks.contains(&"B-NP-plural"));
    for (text, pos) in [("We kept it clean.", "JJ"), ("We sent you books.", "NNS")] {
        let tokens = tokenize(&lex, text);
        assert!(
            tokens[3].readings.iter().any(|r| r.pos == pos),
            "{text}: {tokens:?}"
        );
    }
    let tokens = tokenize(&lex, "She knows it works.");
    assert!(tokens[3].readings.iter().all(|r| r.pos == "VBZ"));
    let tokens = tokenize(&lex, "They didn't call us.");
    assert!(tokens[3].chunks.contains(&"B-VP"), "{tokens:?}");
    let tokens = tokenize(&lex, "Each wheel turns slowly.");
    assert!(tokens[2].chunks.contains(&"B-VP"), "{tokens:?}");
    for preposition in ["for", "with"] {
        let text = format!("We paid {preposition} each delivery boxes.");
        let tokens = tokenize(&lex, &text);
        let head = &tokens[5];
        assert!(head.readings.iter().any(|r| r.pos == "VBZ"));
        assert!(head.readings.iter().any(|r| r.pos == "NNS"));
        assert!(!head.chunks.contains(&"B-VP"), "{tokens:?}");
    }
    let tokens = tokenize(&lex, "The wheel turns.");
    assert!(tokens[2].readings.iter().any(|r| r.pos == "VBZ"));
    let tokens = tokenize(&lex, "Her painting in June.");
    assert!(tokens[1].chunks.contains(&"E-NP-singular"), "{tokens:?}");
    for (text, count) in [
        ("See Fig. 6 for the route.", 1),
        ("We bought a 12 oz. bottle.", 1),
        ("He drew a fig. I watched.", 2),
        ("See Fig.\n\n6 is missing.", 2),
    ] {
        assert_eq!(
            tokenize(&lex, text).iter().filter(|t| t.last).count(),
            count,
            "{text}"
        );
    }
}

#[test]
fn english_compounds_and_predicates_keep_their_boundaries_without_pack_rules() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let lex = Lexicon::load(Path::new(&root), Language::English).unwrap();
    let text = "🙂 A 9-mile ride took a 1.25-hour slot. A 64-MB card was enough.";
    let ts = tokenize(&lex, text);
    for form in ["9-mile", "25-hour", "64-MB"] {
        let token = ts.iter().find(|t| t.raw == form).unwrap();
        assert_eq!(&text[token.start..token.end], form);
        assert!(token.readings.is_empty(), "{token:?}");
    }
    assert_eq!(ts.iter().filter(|t| t.last).count(), 2);
    for (text, separate) in [
        ("We need a 9-miel route.", "miel"),
        ("The count is 9 - miles.", "miles"),
        ("A 6-pages report.", "pages"),
        ("Size: 8-16-MB.", "MB"),
        ("Version 2.4.7-GB.", "GB"),
    ] {
        assert!(
            tokenize(&lex, text).iter().any(|t| t.raw == separate),
            "{text}"
        );
    }
    for (text, owner) in [
        ("Route 23's last stop.", "23"),
        ("Unit ZX-8’s door.", "ZX-8"),
    ] {
        let tokens = tokenize(&lex, text);
        let suffix = &tokens[2];
        assert_eq!(tokens[1].raw, owner);
        assert_eq!(tokens[1].end, suffix.start);
        assert_eq!(suffix.lower, "'s");
        assert!(suffix.readings.iter().any(|r| r.pos == "POS"));
    }
    let ts = tokenize(&lex, "The dusk-painted windows rattled.");
    assert!(ts[0].chunks.contains(&"B-NP-plural"));
    assert!(ts[1].chunks.contains(&"I-NP-plural"));
    assert!(ts[1].readings.is_empty());
    assert!(ts[2].chunks.contains(&"E-NP-plural"));
    for text in [
        "The dusk-painted, windows rattled.",
        "The dusk-painted\n\nwindows rattled.",
        "The dusk-PAINTED windows rattled.",
    ] {
        assert!(
            !tokenize(&lex, text)[1].chunks.contains(&"I-NP-plural"),
            "{text}"
        );
    }

    for text in ["The birds will sing.", "The kids want to skate."] {
        let ts = tokenize(&lex, text);
        assert!(ts[1].chunks.contains(&"E-NP-plural"), "{text}: {ts:?}");
        assert!(ts[2].chunks.contains(&"B-VP"), "{text}: {ts:?}");
        for token in &ts[3..ts.len() - 1] {
            assert!(token.chunks.contains(&"I-VP"), "{text}: {token:?}");
        }
    }
    let ts = tokenize(&lex, "A can of soup stood on a shelf.");
    assert!(ts[1].chunks.contains(&"E-NP-singular"));
    for text in [
        "The guides can show the paintings.",
        "The clerks will file the letter.",
    ] {
        let ts = tokenize(&lex, text);
        assert!(ts[2].chunks.contains(&"B-VP"), "{text}: {ts:?}");
        assert!(
            ts[3].chunks.contains(&"I-VP") && ts[3].chunks.contains(&"B-VP"),
            "{text}: {ts:?}"
        );
    }
    let ts = tokenize(&lex, "A sound plan to restore the harbour was ready.");
    assert!(ts[2].chunks.contains(&"E-NP-singular"));
    let ts = tokenize(&lex, "Notes in chapter 17 explain the diagram.");
    assert!(!ts[2].chunks.contains(&"B-VP"));
    let ts = tokenize(&lex, "We went to Rose's studio.");
    assert!(ts[2].chunks.contains(&"B-PP"));
    assert!(ts[3].readings.iter().any(|r| r.pos == "NNP"));
    assert!(ts[3].readings.iter().all(|r| !r.pos.starts_with("VB")));
}

#[test]
fn packs_choose_contextual_readings_and_group_only_agreeing_neighbours() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&root);
    let packs = Packs::load(root, &root.join("languages"), None, false).unwrap();
    let ru = &packs.by_code("ru").unwrap().lexicon;
    let ts = tokenize(ru, "Она пила воду. Острая пила. Из прочной стали.");
    assert!(ts[1].readings.iter().all(|r| r.lemma == "пить"));
    assert_eq!(ts[1].original_readings(), ru.analyze("пила"));
    assert!(ts[5].readings.iter().any(|r| r.lemma == "пила"));
    assert!(ts[9]
        .readings
        .iter()
        .all(|r| r.lemma == "сталь" && r.pos.ends_with(":R")));
    let ts = tokenize(ru, "Видна чёрная кошка. Очень старые каменные стены.");
    assert!(ts[1].readings.iter().all(|r| !r.pos.starts_with("NN:Fam:")));
    assert!(ts[1]
        .original_readings()
        .iter()
        .any(|r| r.pos.starts_with("NN:Fam:")));
    assert!(ts[1].chunks.contains(&"B-NP-singular"));
    assert!(ts[2].chunks.contains(&"E-NP-singular"));
    assert!(ts[5].chunks.contains(&"B-NP-plural"));
    assert!(ts[6].chunks.contains(&"I-NP-plural"));
    assert!(ts[7].chunks.contains(&"E-NP-plural"));
    for input in ["Старые кошка.", "Старые\n\nстены.", "Старые, стены."]
    {
        assert!(
            !tokenize(ru, input)[0]
                .chunks
                .iter()
                .any(|t| t.starts_with("B-NP")),
            "{input}"
        );
    }
    let en = &packs.by_code("en").unwrap().lexicon;
    for s in ["We may move.", "We may not move.", "We may not even move."] {
        let tokens = tokenize(en, s);
        let t = tokens.iter().find(|t| t.raw == "move").unwrap();
        assert!(
            t.original_readings().len() > 1 && t.readings.len() == 1 && t.readings[0].pos == "VB",
            "{s}: {t:?}"
        );
    }
    let ts = tokenize(en, "We had already left. My best friends left.");
    assert!(ts[2].chunks.contains(&"I-VP") && ts[3].chunks.contains(&"I-VP"));
    assert!(!ts[3].chunks.contains(&"B-VP"));
    assert!(ts[3].readings.iter().all(|r| r.pos == "VBN"));
    assert!(ts[6].readings.iter().all(|r| r.pos == "JJS"));
    assert!(ts[7].chunks.contains(&"E-NP-plural"));
    assert!(ts[8].readings.iter().any(|r| r.pos == "VBD"));
    assert!(ts[8].chunks.contains(&"B-VP"));
    let engine = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    for (s, word, pos) in [
        ("All you need bring are pencils.", "need", "MD"),
        (
            "If this is what you want please contact a lawyer.",
            "please",
            "RB",
        ),
    ] {
        let tokens = tokenize(en, s);
        let t = tokens.iter().find(|t| t.raw == word).unwrap();
        assert_eq!(t.readings.len(), 1, "{s}: {t:?}");
        assert_eq!(t.readings[0].pos, pos);
        let hits = engine
            .check(s, &Default::default(), &Default::default())
            .unwrap();
        assert!(
            !hits.iter().any(|m| matches!(
                m.rule.id.as_str(),
                "MISSING_TO_BEFORE_A_VERB" | "ATD_VERBS_TO_COLLOCATION" | "LR_FALLBACK_EN_CONTROL"
            )),
            "{s}: {hits:?}"
        );
    }
}
