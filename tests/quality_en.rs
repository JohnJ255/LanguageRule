//! English countable subjects, motion destinations and controlled infinitives.
use languagerule::Packs;
use std::{collections::HashSet, env, path::Path};

#[test]
fn agreement_depends_on_the_head_and_the_kind_of_complement() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let path = Path::new(&root);
    let packs = Packs::load(path, &path.join("languages"), Some("en"), false).unwrap();
    let en = packs.by_code("en").unwrap().checker.as_ref().unwrap();
    let check = |text: &str| en.check(text, &HashSet::new(), &HashSet::new()).unwrap();
    // Verify the actual reading, not just the absence of a warning. A
    // contextual choice must never erase the public dictionary readings.
    for (text, word, pos) in [
        ("We may book a small room.", "book", "VB"),
        ("The visitors may dance outside.", "dance", "VB"),
        ("A deer stood beside the river.", "deer", "NN"),
        ("The play ended at midnight.", "play", "NN:UN"),
        ("They stayed with friends.", "with", "IN"),
        ("We turned back.", "back", "RB"),
        ("The road maps we need include the coast.", "maps", "NNS"),
        ("The road maps we need include the coast.", "include", "VBP"),
        (
            "The stories he wants describe the journey.",
            "describe",
            "VBP",
        ),
    ] {
        let tokens = languagerule::tokenize(&en.lexicon, text);
        let token = tokens.iter().find(|t| t.raw == word).unwrap();
        assert!(
            !token.readings.is_empty() && token.readings.iter().all(|r| r.pos == pos),
            "{text}: {token:?}"
        );
        assert_eq!(
            token.original_readings(),
            en.lexicon.analyze(word),
            "{text}"
        );
    }
    for (text, word, keep) in [
        (
            "The coach thinks its still closed on Sundays.",
            "still",
            "RB",
        ),
        ("Have the police arrested him?", "police", "NNS"),
        ("There were so may people at the station.", "people", "NNS"),
        ("For the maps we need include the scale.", "include", "VB"),
        (
            "The notes I need include in this draft are brief.",
            "include",
            "VB",
        ),
        ("They may not book a table.", "book", "VB"),
        ("The May dance was a success.", "dance", "NN"),
        ("A sports car appeared.", "sports", "NNS"),
        ("They will turn back pages.", "back", "NN"),
    ] {
        let tokens = languagerule::tokenize(&en.lexicon, text);
        let token = tokens.iter().find(|t| t.raw == word).unwrap();
        assert!(
            token.readings.iter().any(|r| r.pos.starts_with(keep)),
            "{text}: {token:?}"
        );
    }
    for (id, text, span, replacement) in [
        (
            "LR_FALLBACK_EN_CONTROL",
            "We planned head back after two hours.",
            "head",
            "to head",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "He plans turn around in a few minutes.",
            "turn",
            "to turn",
        ),
        (
            "LR_FALLBACK_EN_PARTITIVE",
            "One of my oldest friends were waiting.",
            "were",
            "was",
        ),
        (
            "LR_FALLBACK_EN_PARTITIVE",
            "Each of them are here.",
            "are",
            "is",
        ),
        (
            "LR_FALLBACK_EN_PARTITIVE",
            "One of our cats have escaped.",
            "have",
            "has",
        ),
        (
            "DO_VBZ_AMBIGUOUS_VERB",
            "Did anybody saw the explosion?",
            "saw",
            "see",
        ),
        (
            "DO_VBZ_AMBIGUOUS_VERB",
            "Did somebody saw the moon?",
            "saw",
            "see",
        ),
        (
            "DO_VBZ_AMBIGUOUS_VERB",
            "Did no one saw the rainbow?",
            "saw",
            "see",
        ),
        (
            "LR_EN_OBJECT_POSSESSIVE",
            "The horse lowered it's head and drank.",
            "it's",
            "its",
        ),
        (
            "LR_EN_OBJECT_POSSESSIVE",
            "The dog turned it's head and barked.",
            "it's",
            "its",
        ),
        (
            "IT_IS",
            "The bird lifted it’s wing and cried.",
            "it’s",
            "its",
        ),
        (
            "MORFOLOGIK_RULE_EN_US",
            "The film was alot longer.",
            "alot",
            "a lot",
        ),
        (
            "MORFOLOGIK_RULE_EN_US",
            "They need alot of fruit.",
            "alot",
            "a lot",
        ),
        (
            "MORFOLOGIK_RULE_EN_US",
            "The bus was abit slower.",
            "abit",
            "a bit",
        ),
        (
            "LR_EN_INTEREST_TOPIC",
            "My sister is very interested on biology.",
            "on",
            "in",
        ),
        (
            "LR_EN_INTEREST_TOPIC",
            "He became interested on ancient history.",
            "on",
            "in",
        ),
        (
            "LR_EN_NEGATIVE_INFINITIVE",
            "I told them not open the door.",
            "not open",
            "not to open",
        ),
        (
            "LR_EN_NEGATIVE_INFINITIVE",
            "She warned me not drink the water.",
            "not drink",
            "not to drink",
        ),
        (
            "LR_EN_INDIRECT_LOCATION",
            "Can you show us were the nearest exit is?",
            "were",
            "where",
        ),
        (
            "LR_EN_INDIRECT_LOCATION",
            "Do you know were the station is?",
            "were",
            "where",
        ),
        (
            "LR_FALLBACK_EN_PRESENT_NUMBER",
            "The old dog disappear at night.",
            "disappear",
            "disappears",
        ),
        (
            "LR_FALLBACK_EN_PRESENT_NUMBER",
            "My train depart at dawn.",
            "depart",
            "departs",
        ),
        (
            "LR_FALLBACK_EN_PRESENT_NUMBER",
            "Their visitor explain the rules.",
            "explain",
            "explains",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "They agreed stay behind until dark.",
            "stay",
            "to stay",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "I planned return to the port this evening.",
            "return",
            "to return",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "We decided head back tomorrow morning.",
            "head",
            "to head",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "We wanted leave after the play.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "The guests wanted leave just before the evening performance.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "They wanted leave before the final stage rehearsal.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "I want leave after the ballet tonight.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "She wanted leave before the start of the concert.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "I planned return to the mountain cabin shortly before dusk.",
            "return",
            "to return",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "We decided walk away just before sunrise.",
            "walk",
            "to walk",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "He agreed head back after the final show.",
            "head",
            "to head",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "The hikers decided turn back a few minutes before nightfall.",
            "turn",
            "to turn",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "They agreed turn back to the old gate after dark.",
            "turn",
            "to turn",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "We agreed stay with the two young guides until dusk.",
            "stay",
            "to stay",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "“We decided turn back before dark,” he said.",
            "turn",
            "to turn",
        ),
        (
            "IT_IS_2",
            "The coach thinks its still closed on Sundays.",
            "its",
            "it's",
        ),
        (
            "MAY_MANY",
            "There were so may people at the station.",
            "may",
            "many",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "I decided work with him.",
            "work",
            "to work",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "The crew wanted leave before dawn.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "My friends wanted leave after the performance.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "Eva wants leave before the evening concert.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "He wanted leave before the meeting.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "They decided stay with her.",
            "stay",
            "to stay",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "We agreed remain with the family.",
            "remain",
            "to remain",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "A guide decided turn around.",
            "turn",
            "to turn",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "The hikers agreed head back.",
            "head",
            "to head",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "She decided walk away.",
            "walk",
            "to walk",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "Our driver decided turn back.",
            "turn",
            "to turn",
        ),
        (
            "MISSING_TO_BEFORE_A_VERB",
            "You would love meet them.",
            "love meet",
            "love to meet",
        ),
        (
            "MISSING_TO_BEFORE_A_VERB",
            "I need log in tomorrow.",
            "need log",
            "need to log",
        ),
        (
            "MISSING_TO_BEFORE_A_VERB",
            "They need log in to their account.",
            "need log",
            "need to log",
        ),
        (
            "MISSING_TO_BEFORE_A_VERB",
            "We need focus on recent events.",
            "need focus",
            "need to focus",
        ),
        (
            "MISSING_TO_BEFORE_A_VERB",
            "We need set up the projector.",
            "need set",
            "need to set",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "They wanted leave after dinner.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "We wanted leave before midnight.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "I want leave as early as possible.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "The hikers wanted leave before the blizzard.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "The sailors planned return to the port.",
            "return",
            "to return",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "I planned return to the mountain cabin.",
            "return",
            "to return",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "My friends agreed wait for him.",
            "wait",
            "to wait",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "We decided wait for the bus.",
            "wait",
            "to wait",
        ),
        (
            "MISSING_TO_BEFORE_A_VERB",
            "She wants go.",
            "wants go",
            "wants to go",
        ),
        (
            "MISSING_TO_BEFORE_A_VERB",
            "I would like go there.",
            "like go",
            "like to go",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "I wanted leave before sunset.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "The children wanted leave after dark.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "“He wants leave at dawn!” she said.",
            "leave",
            "to leave",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "They want return before daybreak.",
            "return",
            "to return",
        ),
        (
            "MISSING_TO_BEFORE_A_VERB",
            "I wanted arrive after midnight.",
            "wanted arrive",
            "wanted to arrive",
        ),
        (
            "HAVE_PART_AGREEMENT",
            "After lunch we had drank all our tea.",
            "drank",
            "drunk",
        ),
        (
            "HAVE_PART_AGREEMENT",
            "The boys had drank juice.",
            "drank",
            "drunk",
        ),
        (
            "HAVE_PART_AGREEMENT",
            "She has already drank it.",
            "drank",
            "drunk",
        ),
        (
            "HAVE_PART_AGREEMENT",
            "Have you ever drank black tea?",
            "drank",
            "drunk",
        ),
        (
            "HAVE_PART_AGREEMENT",
            "I had sang the old song.",
            "sang",
            "sung",
        ),
        (
            "HAVE_PART_AGREEMENT",
            "They had swam across the bay.",
            "swam",
            "swum",
        ),
        ("DO_VBZ", "Did she wrote a letter?", "wrote", "write"),
        (
            "DO_VBZ",
            "“Did they went to the fair?” she asked.",
            "went",
            "go",
        ),
        (
            "DID_PAST",
            "Did you really heard the alarm?",
            "heard",
            "hear",
        ),
        (
            "DO_VBZ_AMBIGUOUS_VERB",
            "Did he saw a rainbow?",
            "saw",
            "see",
        ),
        (
            "DO_VBZ_AMBIGUOUS_VERB",
            "“Did we saw bright lights?” asked Tom.",
            "saw",
            "see",
        ),
        (
            "DO_VBZ_AMBIGUOUS_VERB",
            "Did you ever saw the sunrise?",
            "saw",
            "see",
        ),
        (
            "THERE_S_MANY",
            "There is three green apples in a basket.",
            "There is three green apples",
            "There are three green apples",
        ),
        (
            "THERE_S_MANY",
            "There is seven bottles left.",
            "There is seven bottles",
            "There are seven bottles",
        ),
        (
            "THERE_S_MANY",
            "There is five old buses by the road.",
            "There is five old buses",
            "There are five old buses",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "The guard refused open my window.",
            "open",
            "to open",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "The engineers intend stay in London.",
            "stay",
            "to stay",
        ),
        (
            "LR_FALLBACK_EN_CONTROL",
            "We decided remain at home.",
            "remain",
            "to remain",
        ),
        (
            "LR_EN_MOTION_INTO",
            "They hurried in to a nearby restaurant.",
            "in to",
            "into",
        ),
        (
            "LR_EN_MOTION_INTO",
            "I slid in to my sleeping bag.",
            "in to",
            "into",
        ),
        (
            "LR_EN_MOTION_INTO",
            "He crept in to their narrow passage.",
            "in to",
            "into",
        ),
    ] {
        let (before, after) = text.split_once(span).unwrap();
        let diagnostics = check(text);
        let issue = diagnostics
            .iter()
            .find(|m| m.rule.id == id)
            .unwrap_or_else(|| panic!("{text}: {diagnostics:?}"));
        assert_eq!(
            (issue.offset, issue.length),
            (before.encode_utf16().count(), span.encode_utf16().count()),
            "{text}"
        );
        assert_eq!(
            issue.replacements.first().unwrap().value,
            replacement,
            "{text}"
        );
        assert!(
            en.check(text, &HashSet::from([id]), &HashSet::new())
                .unwrap()
                .iter()
                .all(|m| m.rule.id != id),
            "{text}"
        );
        let fixed = format!("{before}{replacement}{after}");
        assert!(check(&fixed).iter().all(|m| m.rule.id != id), "{fixed}");
    }
    // The editing cache is keyed by spelling, not context. A modal licenses
    // a verb in one occurrence without dictating the answer for the next.
    for (text, suggestions) in [
        (
            "They will alot more food, but the boxes are alot smaller.",
            ["allot", "a lot"],
        ),
        (
            "The boxes are alot smaller, but they will alot more food.",
            ["a lot", "allot"],
        ),
    ] {
        let hits = check(text);
        let first: Vec<_> = hits
            .iter()
            .filter(|m| m.rule.id == "MORFOLOGIK_RULE_EN_US")
            .map(|m| m.replacements[0].value.as_str())
            .collect();
        assert_eq!(first, suggestions, "{text}: {hits:?}");
    }
    let personal = HashSet::from([String::from("alot")]);
    assert!(en
        .check("That story is alot shorter.", &HashSet::new(), &personal)
        .unwrap()
        .iter()
        .all(|m| m.rule.id != "MORFOLOGIK_RULE_EN_US"));
    assert!(check("We saw Alot of Mexico.")
        .iter()
        .flat_map(|m| &m.replacements)
        .all(|r| !r.value.eq_ignore_ascii_case("a lot")));
    for text in [
        "I plan travel in October.",
        "His planned turn back after an hour was a mistake.",
        "They planned a move on Friday.",
        "One of the students who were there was ill.",
        "If one of the keys were missing, would you notice?",
        "One of us and two of them were there.",
        "He thinks it's time to go.",
        "I know it's her paw.",
        "The fox raised its tail.",
        "I asked him not one question.",
        "She told us not only the date but also the time.",
        "The teacher let me open the book.",
        "She wanted me not to open it.",
        "She was interested on Monday.",
        "We were interested on hearing the news.",
        "He was interested on behalf of the town.",
        "Why were the old maps gone?",
        "I asked her, were the doors locked?",
        "We asked when the shops were open.",
        "They proposed that the train arrive on time.",
        "The red car and the blue car arrive together.",
        "The police arrive at dawn.",
        "The sheep arrive at noon.",
        "The family arrive tomorrow.",
        "The crew arrive on time.",
        "The train schedule changed yesterday.",
        "My visitors explain the rules.",
    ] {
        let hits = check(text);
        assert!(
            hits.iter().all(|m| !matches!(
                m.rule.id.as_str(),
                "LR_FALLBACK_EN_CONTROL"
                    | "LR_FALLBACK_EN_PARTITIVE"
                    | "LR_EN_OBJECT_POSSESSIVE"
                    | "LR_EN_NEGATIVE_INFINITIVE"
                    | "LR_EN_INTEREST_TOPIC"
                    | "LR_EN_INDIRECT_LOCATION"
                    | "LR_FALLBACK_EN_PRESENT_NUMBER"
            )),
            "{text}: {hits:?}"
        );
    }
    for text in [
        "Have the police arrested him?",
        "Have the police called you?",
    ] {
        let hits = check(text);
        assert!(
            hits.iter().all(|m| m.rule.id != "AGREEMENT_QUESTION"),
            "{text}: {hits:?}"
        );
    }
    for text in [
        "There is a sports bar in our village.",
        "Here is a games room by the hall.",
        "Here is the goods train for Dover.",
        "There is a clothes shop on the corner.",
        "The problem here is that teachers are tired.",
        "There are three red cars left.",
        "There was a single orange left in the bowl.",
        "There is a little snow left.",
        "There is four times as much ice now.",
        "There is an old radio in the attic.",
        "There are two left shoes by the door.",
        "They hurried in to help a friend.",
        "She crept in to feed the cat.",
        "I walked in to the sound of a violin.",
        "They signed in to the library.",
        "We rushed in to the hotel manager.",
        "They plan work in Europe.",
        "They plan travel in winter.",
        "The guard refused entry to the gate.",
        "Their guide agreed to stay in the house.",
    ] {
        let hits = check(text);
        assert!(
            hits.iter().all(|m| !matches!(
                m.rule.id.as_str(),
                "THERE_S_MANY" | "LR_EN_MOTION_INTO" | "LR_FALLBACK_EN_CONTROL"
            )),
            "{text}: {hits:?}"
        );
    }

    for text in [
        "Did they saw the board?",
        "Did somebody saw a wooden board?",
        "Did anyone saw the log in half?",
        "Did you saw the wood?",
        "“Did you saw a few logs?” he asked.",
        "Did you saw the light wood?",
        "Did you saw a star in half?",
        "Did you found a company?",
        "Did she read the report?",
        "Did they lay the stone?",
        "She saw a rainbow.",
    ] {
        let hits = check(text);
        assert!(
            hits.iter().all(
                |m| !matches!(m.rule.id.as_str(), "DO_VBZ" | "DO_VBZ_AMBIGUOUS_VERB")
                    || m.replacements.is_empty()
            ),
            "{text}: {hits:?}"
        );
    }
    for text in [
        "The staff wanted leave after the meeting.",
        "She wanted leave tomorrow morning.",
        "They wanted leave until tomorrow morning.",
        "He asked for leave before the play.",
        "They requested leave after the performance.",
        "I wrote to HR that I wanted leave before the play.",
        "My supervisor asked if I wanted leave after the recital.",
        "He wanted leave before the annual company play.",
        "The actor wanted leave before the play to visit his mother.",
        "We wanted leave just before the concert to see a doctor.",
        "She wanted leave before the play began.",
        "They wanted leave before the play date.",
        "I wanted leave after the school play.",
        "They wanted leave for two hours before the play.",
        "She wanted leave to attend the play.",
        "We wanted leave after the operation at noon.",
        "We wanted leave before the play next Monday.",
        "They wanted leave from work before the play.",
        "We wanted leave before the final stage rehearsal started.",
        "Our planned return to the old station after the play went well.",
        "She planned return to the station manager after lunch.",
        "His agreed turn back before sunset came as a surprise.",
        "They agreed turn back time was a useful slogan.",
        "We agreed to turn back just before the show.",
        "They decided to head back to town after dinner.",
        "He wanted leave before the board meeting.",
        "They wanted leave after the annual staff meeting.",
        "They wanted leave before a meeting.",
        "She wanted leave after the operation.",
        "The employees wanted leave to attend the concert.",
        "We wanted leave before the concert to see our family.",
        "They wanted leave after the meeting ended.",
        "His agreed stay with my parents was brief.",
        "They refused work with the agency.",
        "She refused travel with him.",
        "He promised work with the farmer.",
        "The agreed stay with us ends next week.",
        "Our planned turn back to shore was delayed.",
        "Her agreed turn back was too late.",
        "A sharp turn back could be dangerous.",
        "His planned return to the station was a surprise.",
        "The larger maps we need include the nearby islands.",
        "The road maps we need include the coast.",
        "The annual reports we need include the following.",
        "The reference books they need contain the answers.",
        "Why would love make them sad?",
        "How would hope help me?",
        "We need log in credentials.",
        "We need set up instructions.",
        "We need focus on market trends.",
        "The officer wanted leave after midnight.",
        "She wanted leave as soon as possible to care for her parents.",
        "The employees wanted leave before lunch.",
        "The staff wanted leave as soon as possible.",
        "We wanted leave after the holidays.",
        "They wanted leave before the operation.",
        "We wanted leave before the storm season.",
        "His planned return to the port was delayed.",
        "They announced their planned return to the village.",
        "The hospital planned return to work.",
        "They planned return to the station manager.",
        "We agreed wait times were too long.",
        "Our agreed wait for the bus was fifteen minutes.",
        "I need help.",
        "I would like support.",
        "If need be, we can wait.",
        "The manager wanted permission to leave.",
        "He wanted leave to visit his parents.",
        "We wanted leave from work.",
        "They requested leave before sunset.",
        "He wanted paid leave before sunrise.",
        "She wanted sick leave after the operation.",
        "The employee wanted leave after dark.",
        "His manager said he wanted leave before dawn.",
        "She wanted leave for a family emergency.",
        "I wanted leave before my wedding.",
        "He wanted leave before Monday.",
        "I wanted leave before sunrise to see a doctor.",
        "The soldiers wanted leave at dusk.",
        "They wanted leave.",
        "I wanted a return ticket before sunset.",
        "They wanted to leave before daybreak.",
    ] {
        let hits = check(text);
        assert!(
            hits.iter().all(|m| !matches!(
                m.rule.id.as_str(),
                "LR_FALLBACK_EN_CONTROL" | "MISSING_TO_BEFORE_A_VERB"
            )),
            "{text}: {hits:?}"
        );
    }
    let hints = check("She wants leave after sunset.");
    assert!(hints
        .iter()
        .any(|m| m.rule.id == "LR_FALLBACK_EN_CONTROL"
            && m.message.contains("permission or time off")));
    // A second VBN is not itself a reason to reject the original form.
    for text in [
        "She drank all her juice.",
        "I've drunk enough tea.",
        "The dog we had drank from a bowl.",
        "The cat that I had drank milk.",
        "The musicians I had sang together.",
        "The man had his coffee and drank it.",
        "The actor had a drink.",
        "He had got a new coat.",
        "They had gotten lost.",
        "We have hung the pictures.",
        "She had rung the bell twice.",
        "Our friends drank tea and sang songs.",
    ] {
        let hits = check(text);
        assert!(
            hits.iter().all(|m| m.rule.id != "HAVE_PART_AGREEMENT"),
            "{text}: {hits:?}"
        );
    }
    // The wider dictionary still exposes the non-standard participle;
    // correcting the standard register must not destroy a valid analysis.
    let readings = en.lexicon.analyze("drank");
    for tag in ["VBD", "VBN"] {
        assert!(readings.iter().any(|r| r.lemma == "drink" && r.pos == tag));
    }
    let ts = languagerule::tokenize(&en.lexicon, "There is three green apples in our garden.");
    assert!(ts[2].readings.iter().all(|r| r.pos == "CD"));
    assert!(ts[3]
        .original_readings()
        .iter()
        .any(|r| r.pos.starts_with("NN")));
    assert!(ts[3].readings.iter().all(|r| r.pos == "JJ"));
    assert!(ts[4].chunks.contains(&"E-NP-plural"));
    assert!(ts[5].chunks.contains(&"B-PP"));
    let ts = languagerule::tokenize(&en.lexicon, "There is five birds left.");
    assert!(ts[4]
        .original_readings()
        .iter()
        .any(|r| r.pos.starts_with("NN")));
    assert!(ts[4].readings.iter().all(|r| r.pos == "VBN"));
    let ts = languagerule::tokenize(&en.lexicon, "There is a sports bar in our village.");
    assert!(ts[3].chunks.contains(&"I-NP-singular"));
    assert!(ts[4].chunks.contains(&"E-NP-singular"));
    assert!(ts[4].original_readings().iter().any(|r| r.pos == "VBP"));
    assert!(ts[4].readings.iter().all(|r| r.pos == "NN"));

    // An optional typographic recommendation is orthogonal to the motion
    // warning. Suppressing it must not suppress a real grammatical repair.
    let text = "She ran in to a little cafe.";
    let hits = check(text);
    assert!(hits.iter().any(|m| m.rule.id == "CAFE_DIACRITIC"
        && m.rule.category.id == "TYPOGRAPHY"
        && m.replacements[0].value == "café"));
    let enabled = en
        .check(text, &HashSet::from(["CAFE_DIACRITIC"]), &HashSet::new())
        .unwrap();
    assert!(enabled.iter().all(|m| m.rule.id != "CAFE_DIACRITIC"));
    assert!(enabled
        .iter()
        .any(|m| m.rule.id == "LR_EN_MOTION_INTO" && m.replacements[0].value == "into"));
}
