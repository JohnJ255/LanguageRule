use languagerule::{tokenize, Packs};
use std::{env, path::Path};

#[test]
fn english_patterns_respect_local_roles_without_swallowing_real_errors() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), Some("en"), false).unwrap();
    let checker = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    let check = |text: &str| {
        checker
            .check(text, &Default::default(), &Default::default())
            .unwrap()
    };
    // Keep the opening-case check alive after genuine clause boundaries;
    // punctuation internal to a name or label is not such a boundary.
    for (text, sentences, error) in [
        ("The U.S. has five lakes.", 1, None),
        ("They argued over U.K. policy.", 1, None),
        ("In the U.K. they use miles.", 1, None),
        ("We grew fruit, e.g. apples.", 1, None),
        ("The park, i.e. the garden, was wet.", 1, None),
        ("Maria J. drove quietly.", 1, None),
        ("Peter A. and Nina B. were both there.", 1, None),
        ("We use Yahoo! to find sites.", 1, None),
        ("He tried 1. d4 d5.", 1, None),
        ("They left the U.S. We stayed.", 2, None),
        ("We left the U.S. they stayed.", 2, Some("they")),
        ("We left the U.S.\n\nthen it rained.", 2, Some("then")),
        ("I picked option C. they left.", 2, Some("they")),
        ("I called James B. he answered.", 2, Some("he")),
        ("Read line 2. go home.", 2, Some("go")),
        ("She said hello! it was late.", 2, Some("it")),
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert_eq!(
            ts.iter().filter(|t| t.first).count(),
            sentences,
            "{text}: {ts:?}"
        );
        let marked = check(text)
            .into_iter()
            .filter(|m| m.rule.id == "UPPERCASE_SENTENCE_START")
            .map(|m| &text[m.offset..m.offset + m.length])
            .collect::<Vec<_>>();
        assert_eq!(marked, error.into_iter().collect::<Vec<_>>(), "{text}");
    }
    for text in [
        "They all work here.",
        "They all met outside.",
        "We all need help.",
        "Mother’s Day is in May.",
        "Do you like Valentine’s Day?",
        "Do you like Valentine's Day?",
        "Building A opened last month.",
        "Team A owns a nice car.",
        "Part A is in print.",
        "Several candidates prefer option A over option B.",
        "A criteria list is ready.",
        "I have a feeling small birds will hide.",
        "The .485 update was ready.",
    ] {
        let matches = check(text);
        assert!(matches.is_empty(), "{text}: {matches:?}");
    }
    for (text, id) in [
        (
            "The chances they had went to another team.",
            "HAVE_PART_AGREEMENT",
        ),
        (
            "The resources the company had were scarce.",
            "HAVE_PART_AGREEMENT",
        ),
        ("It's only leaves and flowers.", "IS_VBZ"),
    ] {
        let matches = check(text);
        assert!(
            !matches.iter().any(|m| m.rule.id == id),
            "{text}: {matches:?}"
        );
    }
    let question = check("Are NASA research projects in trouble?");
    assert!(
        !question
            .iter()
            .any(|m| matches!(m.rule.id.as_str(), "WH_AUX_PROPER_NOUN_AGR" | "HE_VERB_AGR")),
        "{question:?}"
    );
    // A valid participle or an embedded predicate must not license a
    // correction elsewhere in the same clause. Conversely the same
    // trigger without that independent evidence must still fire.
    for (text, id) in [
        (
            "They discussed several other approved projects.",
            "SEVERAL_OTHER",
        ),
        ("We talked at the job fair.", "AT_THE_JOB"),
        ("He was at the job interview.", "AT_THE_JOB"),
        ("There are no firm dates.", "THERE_RE_MANY"),
        ("There are no book reviews here.", "THERE_RE_MANY"),
        ("There were no park benches.", "THERE_RE_MANY"),
        ("There are two inside.", "THERE_RE_MANY"),
        ("There are no known surviving species.", "THERE_RE_MANY"),
        ("There are no red missing coats.", "THERE_RE_MANY"),
        ("There were no known surviving animals.", "THERE_RE_MANY"),
        ("Will those groups travel?", "CAN_I_VBD"),
        ("Could that thought not have occurred to her?", "CAN_I_VBD"),
        (
            "It was announced via some web site that May was back.",
            "SOME_NN_VBP",
        ),
        ("The lesson was offered to grades 4-5.", "TO_NON_BASE"),
        ("She has a sister who's pretty smart.", "WHOS"),
        ("The light here is not good.", "NO_NOT"),
        ("The meaning here is not clear.", "NO_NOT"),
        ("Each seeks to be first.", "EVERY_EACH_SINGULAR"),
        ("Each plans to finish on time.", "EVERY_EACH_SINGULAR"),
        ("I knew I'd break a glass.", "PRP_HAVE_VB"),
        ("We shall begin prolonged talks.", "BEING_BEGIN"),
        ("The pilots begin sustained operations.", "BEING_BEGIN"),
        ("Pilots begin sustained air patrols.", "BEING_BEGIN"),
        (
            "Though many claim that the council will act, I doubt it.",
            "MANY_NN",
        ),
        ("Which of his people knows him?", "PEOPLE_VBZ"),
        ("How did they go from first to worst?", "GETS_WORST"),
        ("I frigging like them!", "PRP_VBG"),
        ("The man we want driving this car is here.", "AFFORD_VBG"),
        ("I am fitting windows in this room.", "PROGRESSIVE_VERBS"),
        ("We know that your buying plan is ready.", "YOUR"),
        ("Thanks for all your continuing work of late.", "YOUR"),
        ("The town we were in was quiet.", "WERE_WHERE"),
        ("That may be it.", "MAY_BE"),
        ("I like Ruby, .NET and Java.", "COMMA_PERIOD"),
        ("Please read www.example.eg for details.", "E_G"),
        ("Please visit sample.com.tr today.", "TR"),
        ("The new app (IM client) works well.", "IM_I_M"),
        ("Do you have a broken toy?", "HAVE_A_VBN"),
        ("He has saw marks on his desk.", "HAVE_PART_AGREEMENT"),
        ("He has saw blades in his store.", "HAVE_PART_AGREEMENT"),
        ("I would like to hear it's going better.", "IT_IS"),
        ("Their site allows you access to books.", "ALLOW_TO_DO"),
        ("I met those who see loved ones trying to read.", "ONES"),
        ("It depends on how much workers know.", "MUCH_COUNTABLE"),
        ("Consider how much firms have paid.", "MUCH_COUNTABLE"),
    ] {
        let found = check(text);
        assert!(!found.iter().any(|m| m.rule.id == id), "{text}: {found:?}");
    }
    for (text, id) in [
        ("How much dogs sleep?", "MUCH_COUNTABLE"),
        ("There are much letters.", "MUCH_COUNTABLE"),
        ("I saw many other.", "SEVERAL_OTHER"),
        ("They are at the job.", "AT_THE_JOB"),
        ("Can you checked the answer?", "CAN_I_VBD"),
        ("There is not time to wait.", "NO_NOT"),
        ("I have break a glass.", "PRP_HAVE_VB"),
        ("I want cooking a meal.", "AFFORD_VBG"),
        ("I am not fitting for that job.", "PROGRESSIVE_VERBS"),
        ("If your using a car, call me.", "YOUR"),
        ("May be I forgot.", "MAY_BE"),
        ("Thank you,.", "COMMA_PERIOD"),
        ("IM hungry.", "IM_I_M"),
        ("They had drank it already.", "HAVE_PART_AGREEMENT"),
        ("He has saw birds in the garden.", "HAVE_PART_AGREEMENT"),
        ("He has spoke words at length.", "HAVE_PART_AGREEMENT"),
        (
            "Each groups to be tested has its own rules.",
            "EVERY_EACH_SINGULAR",
        ),
        (
            "My car stays dry, but his get's very wet.",
            "VERB_APOSTROPHE_S",
        ),
        ("Things went from bad to worst.", "GETS_WORST"),
        ("I writing her!", "PRP_VBG"),
        ("Could this doing harm to our house?", "CAN_I_VBD"),
        (
            "Birds are here, some other tell that we are wrong.",
            "SOME_NN_VBP",
        ),
        ("They want to grades 1-3 now.", "TO_NON_BASE"),
        ("If your using multiple search tools, stop.", "YOUR"),
        ("He should be please with us.", "MD_BE_NON_VBP"),
    ] {
        let found = check(text);
        assert!(found.iter().any(|m| m.rule.id == id), "{text}: {found:?}");
    }
    for text in [
        "If you should be please tell us.",
        "If he can be please tell us now.",
    ] {
        let found = check(text);
        assert!(
            !found.iter().any(|m| matches!(
                m.rule.id.as_str(),
                "MD_BE_NON_VBP" | "SHOULD_BE_DO" | "MUST_BE_DO"
            )),
            "{text}: {found:?}"
        );
    }
    for (text, rule, old, new) in [
        (
            "There are no book on the shelf.",
            "THERE_RE_MANY",
            "book",
            "books",
        ),
        (
            "There were no park in our district.",
            "THERE_RE_MANY",
            "park",
            "parks",
        ),
        (
            "There are many group that we like.",
            "THERE_RE_MANY",
            "group",
            "groups",
        ),
        (
            "There are several book that we need.",
            "THERE_RE_MANY",
            "book",
            "books",
        ),
        (
            "They all played good.",
            "EVERYTHING_WENT_GOOD",
            "good",
            "well",
        ),
        (
            "I thought that he had went to school.",
            "HAVE_PART_AGREEMENT",
            "went",
            "gone",
        ),
        (
            "I know that she has went to school.",
            "HAVE_PART_AGREEMENT",
            "went",
            "gone",
        ),
        (
            "They had went to London.",
            "HAVE_PART_AGREEMENT",
            "went",
            "gone",
        ),
        (
            "I must have wrote a letter.",
            "HAVE_PART_AGREEMENT",
            "wrote",
            "written",
        ),
        (
            "Have Sarah bought the tickets?",
            "WH_AUX_PROPER_NOUN_AGR",
            "Have",
            "Has",
        ),
        (
            "It is looks like a bird.",
            "IS_VBZ",
            "is looks",
            "is looking",
        ),
        ("We need a orange.", "EN_A_VS_AN", "a", "an"),
        ("This is a sports.", "A_NNS", "a sports", "a sport"),
        (
            "Several student attended.",
            "MANY_NN",
            "Several student",
            "Several students",
        ),
        ("A apple rolled.", "EN_A_VS_AN", "A", "An"),
        (
            "The company a economist joined has moved.",
            "EN_A_VS_AN",
            "a",
            "an",
        ),
        (
            "Do you like Valentine’s day?",
            "CAPITALIZATION",
            "Valentine’s day",
            "Valentine’s Day",
        ),
        (
            "Their mother's day cards look nice.",
            "CAPITALIZATION",
            "mother's day",
            "Mother's Day",
        ),
    ] {
        let alerts = check(text);
        let hit = alerts
            .iter()
            .find(|m| m.rule.id == rule)
            .unwrap_or_else(|| panic!("{text}: {alerts:?}"));
        let pos = text
            .match_indices(old)
            .find(|(at, _)| *at == 0 || text[..*at].ends_with(' '))
            .unwrap()
            .0;
        let start = text[..pos].encode_utf16().count();
        assert_eq!(
            (hit.offset, hit.length),
            (start, old.encode_utf16().count()),
            "{text}"
        );
        assert_eq!(hit.replacements[0].value, new, "{text}");
    }
    for (text, i) in [("They all met.", 1), ("They all work here.", 1)] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(ts[i].original_readings().iter().any(|r| r.pos == "NN:U"));
        assert!(!ts[i].readings.iter().any(|r| r.pos.starts_with("NN")));
        assert!(ts[i].readings.iter().any(|r| r.pos == "PRP"));
        assert!(ts[i].chunks.iter().any(|c| c.starts_with("E-NP")));
    }
    for text in [
        "The .485 update was ready.",
        "We bought a .25 liter bottle.",
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert_eq!(ts.iter().filter(|t| t.first).count(), 1);
        let decimal = ts
            .iter()
            .find(|t| t.raw.starts_with('.') && t.raw.len() > 1)
            .unwrap();
        assert_eq!(&text[decimal.start..decimal.end], decimal.raw);
        assert_eq!(decimal.readings[0].pos, "CD");
    }
    for text in ["Many claim that we knew.", "Few report that they saw him."] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(
            ts[1].readings.iter().all(|r| r.pos == "VBP"),
            "{text}: {ts:?}"
        );
    }
    for text in [
        "Nine millimeter bullet is new.",
        "Six meter cable is ready.",
    ] {
        let ts = tokenize(&checker.lexicon, text);
        assert!(ts[2].chunks.contains(&"E-NP-singular"), "{text}: {ts:?}");
    }
}
