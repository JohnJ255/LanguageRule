use languagerule::{Checker, Language, Lexicon};
use std::{collections::HashSet, env, path::Path, sync::Arc};

fn load(lang: Language) -> Checker {
    let dir = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let path = Path::new(&dir);
    let engine = Checker::load(path, Arc::new(Lexicon::load(path, lang).unwrap())).unwrap();
    let c = &engine.grammar.coverage;
    assert_eq!(
        (c.total, c.off, c.compiled),
        match lang {
            Language::English => (5545, 198, 5347),
            Language::Russian => (892, 24, 868),
            _ => unreachable!(),
        },
        "{:?}",
        c.exclusions
    );
    assert!(c.exclusions.is_empty());
    engine
}

fn verify(c: &Checker, id: &str, text: &str, marked: &str, replacement: &str) {
    let run = |s| c.check(s, &HashSet::new(), &HashSet::new()).unwrap();
    let hits = run(text);
    let (left, right) = text.split_once(marked).unwrap();
    let found = hits
        .iter()
        .find(|m| m.rule.id == id)
        .unwrap_or_else(|| panic!("{text}: {hits:?}"));
    assert_eq!(
        (found.offset, found.length),
        (left.encode_utf16().count(), marked.encode_utf16().count()),
        "{text} {found:?}"
    );
    assert!(
        found.replacements.iter().any(|r| r.value == replacement),
        "{text} {found:?}"
    );
    let clean = format!("{left}{replacement}{right}");
    assert!(run(&clean).iter().all(|m| m.rule.id != id), "{clean}");
}

#[test]
fn units_and_currency_respect_adjacent_symbols_and_utf16() {
    let c = load(Language::English);
    verify(
        &c,
        "UNIT_SPACE",
        "🌡 It was -17°C outside.",
        "-17°C",
        "-17\u{a0}°C",
    );
    verify(&c, "CURRENCY", "We paid 45€ for lunch.", "45€", "€45");
    verify(&c, "CURRENCY", "We paid 72$", "72$", "$72");
    verify(&c, "MULTIPLICATION_SIGN", "Area = 81*14.", "81*14", "81×14");
    for s in [
        "The range is 6–14€.",
        "The report says $1.2m.",
        "Code 7Z240X9872.",
    ] {
        let hits = c.check(s, &HashSet::new(), &HashSet::new()).unwrap();
        assert!(
            hits.iter().all(|m| !matches!(
                m.rule.id.as_str(),
                "CURRENCY" | "UNIT_SPACE" | "MULTIPLICATION_SIGN"
            )),
            "{s}: {hits:?}"
        );
    }
}

#[test]
fn dates_use_one_explicit_clock_for_all_formats() {
    let mut c = load(Language::English);
    c.grammar.set_reference_date(2033, 1, 4).unwrap();
    assert!(c.grammar.set_reference_date(2033, 2, 29).is_err());
    for (input, expected) in [
        ("2032-08-19", "2033-08-19"),
        ("19 August 2032", "19 August 2033"),
        ("August 19, 2032", "August 19, 2033"),
        ("19/08/2032", "19/08/2033"),
        ("08/19/2032", "08/19/2033"),
    ] {
        verify(
            &c,
            "DATE_NEW_YEAR",
            &format!("Review: {input}."),
            input,
            expected,
        )
    }
    c.grammar.set_reference_date(2033, 2, 1).unwrap();
    let hits = c
        .check("Review: 2032-08-19.", &HashSet::new(), &HashSet::new())
        .unwrap();
    assert!(hits.iter().all(|m| m.rule.id != "DATE_NEW_YEAR"));
    verify(
        &c,
        "EN_DATE_WEEKDAY",
        "Meet on Sunday, 1 January 2024.",
        "Sunday, 1",
        "Monday, 1",
    );
}

#[test]
fn grammar_handles_clitics_optional_slots_and_punctuation() {
    let c = load(Language::English);
    verify(
        &c,
        "PRP_JJ",
        "He afraid of sharks.",
        "He afraid",
        "He is afraid",
    );
    verify(
        &c,
        "PRP_JJ",
        "We unable to leave.",
        "We unable",
        "We are unable",
    );
    verify(
        &c,
        "MISSING_TO_BEFORE_A_VERB",
        "They want test it again.",
        "want test",
        "want to test",
    );
    for text in [
        "They want test results.",
        "I need help with my report.",
        "We like tea.",
    ] {
        assert!(
            c.check(text, &HashSet::new(), &HashSet::new())
                .unwrap()
                .iter()
                .all(|m| m.rule.id != "MISSING_TO_BEFORE_A_VERB"),
            "{text}"
        );
    }
    verify(
        &c,
        "SENT_START_CONJUNCTIVE_LINKING_ADVERB_COMMA",
        "Besides we have no map.",
        "Besides",
        "Besides,",
    );
    for text in [
        "Besides him, nobody spoke.",
        "Besides my keys, I lost my hat.",
    ] {
        assert!(
            c.check(text, &HashSet::new(), &HashSet::new())
                .unwrap()
                .iter()
                .all(|m| m.rule.id != "SENT_START_CONJUNCTIVE_LINKING_ADVERB_COMMA"),
            "{text}"
        );
    }
    verify(&c, "ISEN_T", "It isnn’t ready.", "isnn’t", "isn’t");
    verify(
        &c,
        "MD_BASEFORM",
        "We will arriving tomorrow.",
        "arriving",
        "arrive",
    );
    verify(
        &c,
        "MD_BASEFORM",
        "We will probably arriving tomorrow.",
        "arriving",
        "arrive",
    );
    verify(
        &c,
        "A_RB_NN",
        "We found a surprisingly result.",
        "surprisingly result",
        "surprising result",
    );
    verify(
        &c,
        "NUMBERS_IN_WORDS",
        "Please send the rep0rt.",
        "rep0rt",
        "report",
    );
    verify(
        &c,
        "DEPEND_ON",
        "The result depends of the weather.",
        "depends of",
        "depends on",
    );
}

#[test]
fn a_personal_spelling_only_protects_its_own_name_for_one_call() {
    let c = load(Language::English);
    let name = "New Yrok";
    let text = "We visited New Yrok last week. We will arriving tomorrow.";
    let custom = c
        .check(text, &HashSet::new(), &HashSet::from(["yrok".to_owned()]))
        .unwrap();
    assert!(
        custom
            .iter()
            .all(|m| !m.rule.id.contains("SPELLING") && !m.rule.id.starts_with("MORFOLOGIK")),
        "{custom:?}"
    );
    assert!(custom.iter().any(|m| m.rule.id == "MD_BASEFORM"));
    verify(&c, "EN_MULTITOKEN_SPELLING_TWO", text, name, "New York");
}

#[test]
fn russian_signs_belong_to_the_corrected_range() {
    let c = load(Language::Russian);
    for (subject, verb, correct) in [
        ("Он", "оказал", "проявил"),
        ("Она", "оказала", "проявила"),
        ("Они", "оказали", "проявили"),
    ] {
        let marked = format!("{verb} заботу");
        verify(
            &c,
            "okazat_zabotu",
            &format!("{subject} {marked} о гостях."),
            &marked,
            &format!("{correct} заботу"),
        );
    }
    verify(
        &c,
        "Parnoje_upotrebl_NI",
        "Он не увидел не брата, не сестры.",
        "не брата, не сестры",
        "ни брата, ни сестры",
    );
    for (sentence, blocked) in [
        ("Контактный тел. указан внизу.", "Unify_Adj_NN_case"),
        ("Гости как следует поужинали.", "Verb_and_Verb"),
        ("Они как попало расселись на полу.", "Verb_and_Verb"),
    ] {
        let hits = c.check(sentence, &HashSet::new(), &HashSet::new()).unwrap();
        assert!(
            hits.iter().all(|m| m.rule.id != blocked),
            "{sentence}: {hits:?}"
        );
    }
    verify(
        &c,
        "Kogda_to1",
        "Когда мастер устал то ему пора домой.",
        " то ему",
        ", то ему",
    );
    verify(
        &c,
        "Verb_comma_Verb",
        "Они смеялись радовались встрече.",
        "смеялись радовались",
        "смеялись, радовались",
    );
}

#[test]
fn local_templates_cannot_silently_drop_nonexistent_slots() {
    let xml = r#"<rules><category id="X"><rule id="LOCAL">
        <pattern><token>te</token><token>la</token></pattern>
        <message>Test</message><suggestion>\1 to \3</suggestion>
    </rule></category></rules>"#;
    let err = Checker::from_text(include_str!("packs/xx/lexicon.tsv"), xml)
        .err()
        .unwrap();
    assert!(err.to_string().contains("capture reference"));
}

#[test]
fn left_context_accepts_an_absent_predecessor_without_crossing_sentences() {
    let xml = r#"<rules><category id="X"><rule id="LEFT">
      <pattern><token negate="yes">no</token><marker><token>la</token></marker></pattern>
      <message>Change <suggestion>le</suggestion>.</message>
    </rule></category></rules>"#;
    let checker = Checker::from_text(include_str!("packs/xx/lexicon.tsv"), xml).unwrap();
    for text in ["la", "la. la.", "no la. la.", "no la.", "🌲 la."] {
        let hits = checker
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap();
        let count = text
            .split_whitespace()
            .filter(|w| w.starts_with("la"))
            .count()
            - text.matches("no la").count();
        assert_eq!(hits.len(), count, "{text}");
        assert!(hits
            .iter()
            .all(|h| h.length == 2 && h.replacements[0].value == "le"));
    }
}

#[test]
fn local_agreement_and_overlap_preserve_valid_alternatives() {
    let dir = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let path = Path::new(&dir);
    let packs = languagerule::Packs::load(path, &path.join("languages"), None, false).unwrap();
    let en = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    let ru = packs.by_code("ru").unwrap().checker.as_ref().unwrap();
    for (text, span, first) in [
        ("We no will return.", "no will", "will not"),
        ("She no can wait.", "no can", "cannot"),
        ("They no like coffee.", "They no", "They don't"),
    ] {
        verify(en, "PRP_NO_VB", text, span, first);
        let hits = en.check(text, &HashSet::new(), &HashSet::new()).unwrap();
        let hit = hits.iter().find(|m| m.rule.id == "PRP_NO_VB").unwrap();
        assert_eq!(hit.replacements[0].value, first);
    }
    for (text, span, first) in [
        (
            "Does somebody can help?",
            "Does somebody can",
            "Can somebody",
        ),
        ("Does he can swim?", "Does he can", "Can he"),
    ] {
        verify(en, "DOES_XX_CAN", text, span, first);
    }
    verify(
        en,
        "SEVERAL_OTHER",
        "She met the pilot and several other.",
        "other",
        "others",
    );
    verify(
        en,
        "MANY_NN",
        "We read several book.",
        "several book",
        "several books",
    );
    verify(
        ru,
        "LR_RU_NEGATED_LOOK",
        "Несмотря под ноги, он шёл по тропе.",
        "Несмотря",
        "Не смотря",
    );
    verify(
        ru,
        "LR_RU_NEGATED_LOOK",
        "Она шла, несмотря вниз.",
        "несмотря",
        "не смотря",
    );
    verify(
        ru,
        "LR_RU_NEGATED_TIME",
        "Он не когда не видел звёзд.",
        "не когда",
        "никогда",
    );
    verify(
        ru,
        "LR_RU_JOIN_HYPHEN",
        "Мне досталось пол лимона.",
        "пол лимона",
        "пол-лимона",
    );
    verify(
        ru,
        "LR_RU_JOIN_HYPHEN",
        "На нём был светло серый шарф.",
        "светло серый",
        "светло-серый",
    );
    verify(
        ru,
        "LR_RU_INDEFINITE_PARTICLE",
        "Найди кого нибудь.",
        "кого нибудь",
        "кого-нибудь",
    );
    verify(
        ru,
        "LR_FALLBACK_RU_PRONOUN_PAST",
        "Мы вернулся вечером.",
        "вернулся",
        "вернулись",
    );
    verify(
        ru,
        "SoglasovaniePNN_Verb",
        "Они вернулся вечером.",
        "Они вернулся",
        "Они вернулись",
    );
    let off = ru
        .check(
            "Они вернулся вечером.",
            &HashSet::from(["SoglasovaniePNN_Verb"]),
            &HashSet::new(),
        )
        .unwrap();
    assert!(off.iter().all(|m| !matches!(
        m.rule.id.as_str(),
        "LR_FALLBACK_RU_PRONOUN_PAST" | "SoglasovaniePNN_Verb"
    )));
    for valid in [
        "Они вернулись утром.",
        "Подмели пол у окна.",
        "Ей досталось пол большого яблока.",
        "Мы выбрали то самое платье.",
        "Он вернул наконец то, что взял.",
        "Несмотря на шум, она спала.",
        "Не смотря по сторонам, он шёл по улице.",
        "Я не когда не надо, а когда удобно прихожу.",
        "Я не знаю, когда не будет дождя.",
    ] {
        assert!(
            ru.check(valid, &HashSet::new(), &HashSet::new())
                .unwrap()
                .iter()
                .all(|m| !m.rule.id.starts_with("LR_")),
            "{valid}"
        );
    }
    verify(
        en,
        "PREPOSITION_VERB",
        "They studied the propose for months.",
        "propose",
        "proposal",
    );
    verify(
        en,
        "HE_VERB_AGR",
        "He walk across the bridge.",
        "walk",
        "walks",
    );
    verify(
        en,
        "LR_FALLBACK_EN_PAST_NUMBER",
        "The child were quiet.",
        "were",
        "was",
    );
    verify(
        en,
        "LR_EN_COUNT_NOUN",
        "She packed three book in a hurry.",
        "book",
        "books",
    );
    let count = "They found four ticket in the car.";
    verify(en, "LR_EN_COUNT_NOUN", count, "ticket", "tickets");
    for (disabled, visible) in [("LR_EN_COUNT_NOUN", "CD_NN"), ("CD_NN", "LR_EN_COUNT_NOUN")] {
        let hits = en
            .check(count, &HashSet::from([disabled]), &HashSet::new())
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule.id, visible);
        assert_eq!(hits[0].replacements[0].value, "tickets");
    }
    verify(
        en,
        "EN_MULTITOKEN_SPELLING_TWO",
        "new Yrok is a city.",
        "new Yrok",
        "New York",
    );
    verify(
        ru,
        "LR_RU_HALF_DURATION",
        "Через пол месяца наступит весна.",
        "пол месяца",
        "полмесяца",
    );
    verify(
        ru,
        "LR_RU_DOUBLE_COMPARATIVE",
        "Путь стал более интереснее.",
        "более интереснее",
        "интереснее",
    );
    verify(
        ru,
        "LR_RU_CLAUSE_COMMA",
        "Саша думал что все спят.",
        " что",
        ", что",
    );
    verify(
        ru,
        "LR_FALLBACK_RU_PAST_SUBJECT",
        "У двери стояла стол.",
        "стояла",
        "стоял",
    );
    verify(
        ru,
        "LR_FALLBACK_RU_REFLEXIVE",
        "Ей нравиться танцевать.",
        "нравиться",
        "нравится",
    );
    for (checker, samples) in [
        (
            en,
            &[
                "I wish the child were here.",
                "The orchestra played for two hours.",
                "We bought two red apples.",
                "They saw three deer near the river.",
                "Have you seen her?",
                "The old bridge was safe.",
            ][..],
        ),
        (
            ru,
            &[
                "Она хотела ему нравиться.",
                "Нам пришлось учиться.",
                "На улице гуляли дети.",
                "За столом рисовала дом.",
                "Я думаю, что он придёт.",
                "Он сказал что угодно.",
                "Место было более тихим.",
                "Подруга вымыла пол в доме.",
            ][..],
        ),
    ] {
        for sample in samples {
            let hits = checker
                .check(sample, &HashSet::new(), &HashSet::new())
                .unwrap();
            assert!(
                hits.iter().all(|m| !m.rule.id.starts_with("LR_")),
                "{sample}: {hits:?}"
            );
        }
    }
    let text = "В комнате стояла стол.";
    let id = "LR_FALLBACK_RU_PAST_SUBJECT";
    assert!(ru
        .check(text, &HashSet::new(), &HashSet::new())
        .unwrap()
        .iter()
        .any(|m| m.rule.id == id));
    assert!(ru
        .check(text, &HashSet::from([id]), &HashSet::new())
        .unwrap()
        .iter()
        .all(|m| m.rule.id != id));
}

#[test]
fn complements_and_online_addresses_do_not_create_phantom_verbs() {
    let c = load(Language::English);
    for text in [
        "“Where?” she whispered.",
        "\"Stop!\" shouted George.",
        "“Ready?” asked the pilot.",
    ] {
        let hits = c.check(text, &HashSet::new(), &HashSet::new()).unwrap();
        assert!(
            hits.iter().all(|m| m.rule.id != "UPPERCASE_SENTENCE_START"),
            "{text}: {hits:?}"
        );
    }
    for text in ["“Where?” we left.", "“Stop!”\n\nshe whispered."] {
        assert!(
            c.check(text, &HashSet::new(), &HashSet::new())
                .unwrap()
                .iter()
                .any(|m| m.rule.id == "UPPERCASE_SENTENCE_START"),
            "{text}"
        );
    }
    for s in [
        "Was she right?",
        "What is it like?",
        "Was it OK to call?",
        "It sure was.",
        "Were they compassionate?",
        "When is it back?",
        "Have you pray’d before?",
    ] {
        let hits = c.check(s, &HashSet::new(), &HashSet::new()).unwrap();
        assert!(
            hits.iter().all(|m| !matches!(
                m.rule.id.as_str(),
                "HOW_DO_I_VB" | "IT_IS_2" | "BE_PART_AGREEMENT_2" | "MORFOLOGIK_RULE_EN_US"
            )),
            "{s}: {hits:?}"
        );
    }
    for address in [
        "harbor.it",
        "reader+mail@example.test",
        "https://www.example.test/a/b?q=7",
    ] {
        let text = format!("See {address}. She can sings.");
        let ts = languagerule::tokenize(&c.lexicon, &text);
        assert_eq!(ts[1].raw, address);
        assert_eq!(ts[2].raw, ".");
        assert!(ts[3].first);
        verify(&c, "MD_BASEFORM", &text, "sings", "sing");
    }
    let ts = languagerule::tokenize(&c.lexicon, "The end.Next page.");
    assert!(ts.iter().any(|t| t.first && t.raw == "Next"));
}

#[test]
fn demonstratives_can_be_subjects_and_possessives_can_have_modifiers() {
    let c = load(Language::English);
    for text in ["She dose not write books.", "He dose not live here."] {
        verify(&c, "DOSE_DOES", text, "dose", "does");
    }
    for text in [
        "I wonder if it worth staying.",
        "She wondered if it worth calling again.",
    ] {
        verify(&c, "PRP_JJ", text, "it worth", "it is worth");
    }
    for text in [
        "It is a museum in its own right although recent visitors have been disappointed.",
        "It was a success in its own right although subsequent studies were limited.",
    ] {
        let ts = languagerule::tokenize(&c.lexicon, text);
        let word = ts.iter().find(|t| t.lower == "right").unwrap();
        assert!(
            word.chunks.iter().any(|tag| tag.starts_with("E-NP")),
            "{text}: {:?}",
            word.chunks
        );
        let conjunction = ts.iter().find(|t| t.lower == "although").unwrap();
        assert!(
            !conjunction.chunks.iter().any(|tag| tag.contains("-NP")),
            "{text}"
        );
    }
    for text in [
        "This costs a fortune.",
        "This concerns me.",
        "This forms a small circle.",
        "These support the bridge.",
        "How much do those cost?",
        "I hope these help.",
        "We admired its unusually bright roof.",
        "The house kept its surprisingly low ceiling.",
        "We chose its first two chapters.",
        "They decided to leave.",
        "She offered help.",
        "He agreed with his sister.",
        "She promised him a ring.",
        "Their playing in the park made us smile.",
        "Their waiting for us meant a lot.",
        "Their looking at me was awkward.",
        "Its late arrival worried me.",
        "Its large, round eyes were open.",
        "Is it worth trying?",
        "She doses the medicine.",
        "The dose is small.",
    ] {
        let hits = c.check(text, &HashSet::new(), &HashSet::new()).unwrap();
        assert!(hits.is_empty(), "{text}: {hits:?}");
    }
    verify(&c, "THIS_NNS_VB", "This forms are ready.", "This", "These");
    verify(
        &c,
        "THIS_NNS",
        "I bought these book.",
        "these book",
        "these books",
    );
    verify(&c, "ITS_TO_IT_S", "Its nearly dark outside.", "Its", "It's");
    verify(
        &c,
        "LR_FALLBACK_EN_ITS_PREDICATE",
        "Its late, but we can go.",
        "Its",
        "It's",
    );
    verify(
        &c,
        "LR_FALLBACK_EN_THEIR_PROGRESSIVE",
        "Their looking at him.",
        "Their",
        "They're",
    );
    for (text, verb, form) in [
        ("She decided buy a ticket.", "buy", "to buy"),
        ("They agreed help us.", "help", "to help"),
        ("We decided return before the rain.", "return", "to return"),
        ("We refused follow them.", "follow", "to follow"),
    ] {
        verify(&c, "LR_FALLBACK_EN_CONTROL", text, verb, form);
    }
}

#[test]
fn context_repairs_require_a_compatible_subject_object_or_destination() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let path = Path::new(&root);
    let packs = languagerule::Packs::load(path, &path.join("languages"), None, false).unwrap();
    let en = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    let ru = packs.by_code("ru").unwrap().checker.as_ref().unwrap();
    for (id, text, marked, fixed) in [
        (
            "LR_FALLBACK_RU_PAST_SUBJECT",
            "До станции остался одна минута.",
            "остался",
            "осталась",
        ),
        (
            "LR_FALLBACK_RU_PAST_SUBJECT",
            "У ворот стояла один грузовик.",
            "стояла",
            "стоял",
        ),
        (
            "LR_RU_CLAUSE_COMMA",
            "Он задержался чтобы не промокнуть.",
            " чтобы",
            ", чтобы",
        ),
        (
            "LR_RU_CLAUSE_COMMA",
            "Мы вышли рано чтоб не опоздать.",
            " чтоб",
            ", чтоб",
        ),
        (
            "LR_RU_CLAUSE_COMMA",
            "Она спросила отчего я молчу.",
            " отчего",
            ", отчего",
        ),
        (
            "LR_RU_CLAUSE_COMMA",
            "Ты понимаешь отчего он грустит?",
            " отчего",
            ", отчего",
        ),
        (
            "LR_RU_WHOSE_PARTICLE",
            "Он заметил чью то сумку.",
            "чью то",
            "чью-то",
        ),
        (
            "LR_RU_WHOSE_PARTICLE",
            "Чьи то ключи пропали.",
            "Чьи то",
            "Чьи-то",
        ),
        (
            "Verb_number",
            "🙂. Вера и Оля вышла из дома.",
            "Вера и Оля вышла",
            "Вера и Оля вышли",
        ),
        (
            "Verb_number",
            "Маша и Даша пошла в парк.",
            "Маша и Даша пошла",
            "Маша и Даша пошли",
        ),
        (
            "LR_FALLBACK_RU_POSSESSIVE",
            "Они потеряли мой ключи.",
            "мой",
            "мои",
        ),
        (
            "LR_FALLBACK_RU_POSSESSIVE",
            "Маша потеряла свой перчатки.",
            "свой",
            "свои",
        ),
    ] {
        verify(ru, id, text, marked, fixed);
        assert!(
            ru.check(text, &HashSet::from([id]), &HashSet::new())
                .unwrap()
                .iter()
                .all(|m| m.rule.id != id),
            "{text}"
        );
    }
    for (id, text, marked, fixed) in [
        (
            "LR_EN_MOTION_INTO",
            "They jumped in to the pool.",
            "in to",
            "into",
        ),
        (
            "LR_EN_MOTION_INTO",
            "She stepped in to her car.",
            "in to",
            "into",
        ),
        (
            "THERE_S_MANY",
            "There is four children in the garden.",
            "There is four children",
            "There are four children",
        ),
        (
            "THERE_S_MANY",
            "There is 3 birds by the lake.",
            "There is 3 birds",
            "There are 3 birds",
        ),
        (
            "THERE_S_MANY",
            "There is two times to choose from.",
            "There is two times",
            "There are two times",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "My friends intend travel to Spain.",
            "travel",
            "to travel",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "She plans move into a new house.",
            "move",
            "to move",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "The boys decided return before the rain.",
            "return",
            "to return",
        ),
    ] {
        verify(en, id, text, marked, fixed);
        assert!(
            en.check(text, &HashSet::from([id]), &HashSet::new())
                .unwrap()
                .iter()
                .all(|m| m.rule.id != id),
            "{text}"
        );
    }
    for (checker, samples) in [
        (
            ru,
            &[
                "До дома оставалось два километра.",
                "До станции оставалась одна остановка.",
                "У реки стоял один дом.",
                "Я не знаю отчего.",
                "Не то чтобы он испугался.",
                "Он сделал это не для того, чтобы не платить.",
                "Чтобы не промокнуть, я взял плащ.",
                "Чьё то письмо, которое ты держишь в руке?",
                "Скажи, чьи это книги.",
                "Они проверили свой билет.",
                "Он принёс свои вещи.",
                "Мы ждали своих друзей.",
                "Витя встретил моих родителей.",
                "Мы шли по своей улице.",
                "Вера и Оля вышли из дома.",
            ][..],
        ),
        (
            en,
            &[
                "He climbed in to help his brother.",
                "She walked in to the sound of applause.",
                "They signed in to the website.",
                "He turned the paper in to his teacher.",
                "There is one boat in the harbor.",
                "There is a pile of books on the desk.",
                "There is three miles to go.",
                "There is three times as much snow as last winter.",
                "There is 4 times more water in this tank.",
                "There are six children by the tree.",
                "They plan a trip to Norway.",
                "They plan travel to Spain.",
                "They plan work on the bridge.",
                "Our plan worked.",
                "The new plans arrived yesterday.",
                "She agreed to move to a new house.",
                "We offered help to our friends.",
            ][..],
        ),
    ] {
        for text in samples {
            let hits = checker
                .check(text, &HashSet::new(), &HashSet::new())
                .unwrap();
            assert!(
                hits.iter().all(|m| !m.rule.id.starts_with("LR_")
                    && !matches!(
                        m.rule.id.as_str(),
                        "THERE_S_MANY" | "Verb_number" | "IN_TO_INTO"
                    )),
                "{text}: {hits:?}"
            );
        }
    }

    // A paired noun may denote two roles of the same person. Do not
    // manufacture a plural correction for an ambiguous XML warning.
    for text in [
        "Подруга и коллега приехала утром.",
        "Отец с сыном вышел во двор.",
    ] {
        let hits = ru.check(text, &HashSet::new(), &HashSet::new()).unwrap();
        assert!(
            hits.iter()
                .filter(|m| m.rule.id == "Verb_number")
                .all(|m| m.replacements.is_empty()),
            "{text}: {hits:?}"
        );
    }
    let tokens = languagerule::tokenize(&en.lexicon, "There is four children in the garden.");
    assert!(tokens[2]
        .original_readings()
        .iter()
        .any(|r| r.pos.starts_with("NN")));
    assert!(tokens[2].readings.iter().all(|r| r.pos == "CD"));
    assert!(tokens[3].chunks.contains(&"E-NP-plural"));
    assert!(tokens[4].chunks.contains(&"B-PP"));
    for text in [
        "There is six times as much light here.",
        "There is 3 times less noise now.",
    ] {
        let tokens = languagerule::tokenize(&en.lexicon, text);
        assert!(tokens[2].chunks.contains(&"B-ADVP"), "{text}");
        assert!(tokens[3].chunks.contains(&"I-ADVP"), "{text}");
    }
}

#[test]
fn russian_context_distinguishes_modifiers_predicates_and_distances() {
    let c = load(Language::Russian);
    for text in [
        "Она жила километрах в трёх от станции.",
        "Они стояли шагах в двадцати от ворот.",
        "Мальчик остался метрах в десяти от берега.",
        "Мы говорили о своих планах.",
        "Он стоял в своём доме.",
        "Мы искали место для встречи.",
        "Никто не знал куда.",
        "Он сказал когда угодно.",
        "Возьми что хочешь.",
        "Небылицы и были.",
        "Брат положил ложку на стол.",
        "Катя купила новое платье.",
        "Она надела старую шляпу.",
    ] {
        let hits = c.check(text, &HashSet::new(), &HashSet::new()).unwrap();
        assert!(
            hits.iter().all(|m| !m.rule.id.starts_with("LR_")
                && !matches!(m.rule.id.as_str(), "O_P_padeg" | "MORFOLOGIK_RULE_RU_RU")),
            "{text}: {hits:?}"
        );
    }
    for (text, error, expected) in [
        ("Кот ложит лапу на стекло.", "ложит", "кладёт"),
        ("Дети ложат вещи на пол.", "ложат", "кладут"),
        ("Он ложил ключи в ящик.", "ложил", "клал"),
        ("Я небыл знаком с ней.", "небыл", "не был"),
        ("Она небыла на станции.", "небыла", "не была"),
        ("Мы незнали этого.", "незнали", "не знали"),
    ] {
        let hits = c.check(text, &HashSet::new(), &HashSet::new()).unwrap();
        assert!(
            hits.iter().any(|m| m.rule.id == "MORFOLOGIK_RULE_RU_RU"
                && m.replacements.first().is_some_and(|r| r.value == expected)),
            "{text} {hits:?}"
        );
        assert!(
            !c.check(text, &HashSet::new(), &HashSet::from([error.to_string()]))
                .unwrap()
                .iter()
                .any(|m| m.rule.id == "MORFOLOGIK_RULE_RU_RU"),
            "{text}"
        );
    }
    verify(
        &c,
        "Unify_Adj_NN_gender",
        "Катя купила новое тетрадь.",
        "новое тетрадь",
        "новую тетрадь",
    );
    verify(
        &c,
        "LR_FALLBACK_RU_POSSESSIVE",
        "Мы говорили о своём планах.",
        "своём",
        "своих",
    );
    verify(
        &c,
        "Unify_PADJ_NN_gender",
        "Он был уверен в моём силах.",
        "моём силах",
        "моих силах",
    );
    for (text, fragment, edit) in [
        ("Я понял почему дверь закрыта.", " почему", ", почему"),
        ("Она узнала откуда пришло письмо.", " откуда", ", откуда"),
        ("Никто не знал куда он ушёл.", " куда", ", куда"),
        (
            "Они нашли место где можно было бы переночевать.",
            " где",
            ", где",
        ),
    ] {
        verify(&c, "LR_RU_CLAUSE_COMMA", text, fragment, edit);
    }
}
