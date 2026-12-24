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
        ("He edited the setup.rb file.", 1, None),
        ("The choice “Who came?” would interest them.", 1, None),
        ("He said “Who came?” they waited.", 2, Some("they")),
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
        let units: Vec<u16> = text.encode_utf16().collect();
        let marked = check(text)
            .into_iter()
            .filter(|m| m.rule.id == "UPPERCASE_SENTENCE_START")
            .map(|m| String::from_utf16(&units[m.offset..m.offset + m.length]).unwrap())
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
    // The past tense has two overlapping number diagnostics. Checking
    // only the winner would mask a second alert on the same possessor.
    for text in [
        "There was a children's contest.",
        "There was a women's choir.",
        "There was a men's and women's league.",
        "There is a children's play at school.",
    ] {
        let found = check(text);
        assert!(
            found
                .iter()
                .all(|h| !matches!(h.rule.id.as_str(), "THERE_S_MANY" | "THERE_WAS_MANY")),
            "{text}: {found:?}"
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
        (
            "The team has a range of desk and floor lamps.",
            "A_COLLECTIVE_OF_NN",
        ),
        ("There is a men's and women's league.", "THERE_S_MANY"),
        ("We don't each own a farm.", "I_DONT_DT"),
        ("They do not each take a ticket.", "I_DONT_DT"),
        (
            "I could stay, but he might by working late.",
            "BY_PASSIVE_PARTICIPLE_BE",
        ),
        ("We invited Alice, Bob and me home.", "CONFUSION_OF_ME_I"),
        (
            "She invited Jane, Fred and me home on Friday.",
            "CONFUSION_OF_ME_I",
        ),
        ("Please take Mary and me off the list.", "CONFUSION_OF_ME_I"),
        ("Let's all three of us walk home.", "LETS_LET"),
        ("Let's all five of us call him.", "LETS_LET"),
        (
            "Much of our food in these shops comes from Italy.",
            "POSSESSIVE_APOSTROPHE",
        ),
        (
            "The effect of these drugs comes later.",
            "POSSESSIVE_APOSTROPHE",
        ),
        (
            "A sign of the times comes to mind.",
            "POSSESSIVE_APOSTROPHE",
        ),
        ("Each children's book was checked.", "EACH_EVERY_NNS"),
        ("Each children's book was checked.", "AGREEMENT_SENT_START"),
        ("We tried to better form the groups.", "TYPO_FORM_FROM"),
        ("I can handle the problems this causes.", "THIS_NNS_VB"),
        ("Here the problem lies with us.", "THERE_MISSING_VERB"),
        ("Here the difference lies in cost.", "THERE_MISSING_VERB"),
        ("The general's march was delayed.", "LOWERCASE_MONTHS"),
        (
            "Any ideas on how to fix this are welcome.",
            "PLURAL_VERB_AFTER_THIS",
        ),
        (
            "It is vital to housing and related services.",
            "IT_IS_JJ_TO_VBG",
        ),
        ("Why did the group called 'Fire' leave?", "DID_PAST"),
        ("Why did the band called 'Sun' win?", "DID_PAST"),
        ("These were cruise ship passengers.", "BEEN_PART_AGREEMENT"),
        ("Was it guilt by association?", "BE_PART_AGREEMENT_2"),
        (
            "He is the kind of expert we want running the test.",
            "AFFORD_VBG",
        ),
        ("I look forward to rain.", "ADMIT_ENJOY_VB"),
        ("I look forward to snow.", "ADMIT_ENJOY_VB"),
        ("This does wonders for the team.", "THIS_NNS"),
        ("This does wonders for the team.", "DID_BASEFORM"),
        ("This tool does prices in pounds.", "DID_BASEFORM"),
        ("Has he amazing ideas?", "PRP_VBG"),
        (
            "Where are her old friends who knew our cat and who saw him yesterday?",
            "COMMA_COMPOUND_SENTENCE_2",
        ),
        ("It seems to me you know them.", "PRP_COMMA"),
        ("It appears to me she won't be here.", "PRP_COMMA"),
        ("Jane D. Ive works here.", "IVE_CONTRACTION"),
        ("Please include <!-- hidden --> in the file.", "ARROWS"),
        ("She is reading, and lets out a sigh.", "LETS_LET"),
        (
            "Do you know the author who wrote the book and who later moved to France?",
            "COMMA_COMPOUND_SENTENCE_2",
        ),
        (
            "Wait, let’s celebrate her arrival.",
            "NOUN_APOSTROPHE_S_VERB",
        ),
        ("Wait, let’s celebrate her arrival.", "PRP_HAVE_VB"),
        ("The workers Sarah needs do not live here.", "DO_TO"),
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
        ("We did not the report.", "I_DONT_DT"),
        ("I didn't the puzzle.", "I_DONT_DT"),
        ("It was a collection of car.", "A_COLLECTIVE_OF_NN"),
        ("There is a men at the door.", "THERE_S_MANY"),
        ("There was a men here.", "THERE_S_MANY"),
        ("There was three men here.", "THERE_S_MANY"),
        ("There was a children's books on the table.", "THERE_S_MANY"),
        ("You could by mistaken.", "BY_PASSIVE_PARTICIPLE_BE"),
        ("I like they're best friends.", "THEYRE_THEIR"),
        ("I like it's design.", "IT_IS_2"),
        ("They like it's color.", "IT_IS_2"),
        ("The idea was try fruit salads.", "BEEN_PART_AGREEMENT"),
        ("Did the pilot called?", "DID_PAST"),
        (
            "The man I watched recommended to read the book.",
            "ADMIT_ENJOY_VB",
        ),
        ("You should try this tools.", "THIS_TOOLS"),
        ("I can handle this problems.", "THIS_TOOLS"),
        ("He is waiting for it's owner.", "IT_IS_2"),
        ("Bring the box --> the display.", "ARROWS"),
        ("The group let's all visitors take photos.", "LETS_LET"),
        ("The school let's all students wear hats.", "LETS_LET"),
        ("He has drank that water.", "HAVE_PART_AGREEMENT"),
        ("His get's really expensive.", "VERB_APOSTROPHE_S"),
        ("I have wrote a message.", "HAVE_PART_AGREEMENT"),
        ("They arrived in march.", "LOWERCASE_MONTHS"),
        (
            "What is this and why do we need it?",
            "COMMA_COMPOUND_SENTENCE_2",
        ),
        (
            "Is this a car and who will drive it?",
            "COMMA_COMPOUND_SENTENCE_2",
        ),
        (
            "I don't know but who can do it?",
            "COMMA_COMPOUND_SENTENCE_2",
        ),
        ("Phil and me work here.", "CONFUSION_OF_ME_I"),
        ("Every children needs a home.", "EACH_EVERY_NNS"),
        ("They chose to stay in it's garden.", "IT_IS_2"),
        ("This dog does runs quickly.", "DID_BASEFORM"),
        ("I look forward to meet you.", "ADMIT_ENJOY_VB"),
        ("They may by surprised.", "BY_PASSIVE_PARTICIPLE_BE"),
        ("The film was shown in it's original form.", "IT_IS"),
        ("I have never wrote before.", "HAVE_PART_AGREEMENT"),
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
            "You can take Mary and myself off the schedule.",
            "CONFUSION_OF_ME_I",
            "myself",
            "me",
        ),
        (
            "She drove John and myself home.",
            "CONFUSION_OF_ME_I",
            "myself",
            "me",
        ),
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
