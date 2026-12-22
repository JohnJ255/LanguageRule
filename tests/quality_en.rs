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
    for (id, text, span, replacement) in [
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
