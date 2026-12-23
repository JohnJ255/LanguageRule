use languagerule::{Checker, Language, Lexicon};
use std::{collections::HashSet, path::Path, sync::Arc};

#[test]
fn compound_properties_require_attested_components_and_a_grammatical_role() {
    let data = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let checker = Checker::load(
        root,
        Arc::new(Lexicon::load(root, Language::English).unwrap()),
    )
    .unwrap();
    let spelling = |text: &str| {
        checker
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap()
            .into_iter()
            .filter(|m| m.rule.id == "MORFOLOGIK_RULE_EN_US")
            .collect::<Vec<_>>()
    };

    for text in [
        "She described her self-disgust.",
        "We discussed shame and self-hatred.",
        "He struggled with self-contempt.",
        "His self-criticism was harsh.",
        "We talked about self-denial.",
        "She struggled with self-loathing.",
        "We celebrated self-growth.",
        "They promote self-knowledge.",
        "A new class encourages self-mastery.",
        "A short essay explored self-identity.",
        "They discussed self-injury.",
        "A sandy-haired child laughed.",
        "The sailor was curly-haired.",
        "The cottages are red-roofed.",
        "She made a six-sided box.",
        "The mill is wind-powered.",
        "This desk is four-legged.",
        "A solid-bodied instrument appeared.",
        "The turbine is solar-powered.",
        "The town was debt-ridden.",
        "The park is smoke-filled.",
        "The lantern was battery-operated.",
        "The dog was long-eared.",
        "The robot is voice-activated.",
        "We booked a three-star hotel.",
        "A top-rated novel appeared.",
        "The owners are risk-averse.",
        "The family is health-conscious.",
        "She found a nano-sized particle.",
        "The device captures pico-sized particles.",
        "We sold three-quarters of the stock.",
        "They placed two-fifths of the votes.",
        "A late-hour meeting ended.",
        "The single-bedroom cabin sold.",
        "They opened a double-door cabinet.",
        "She can touch-type.",
        "We plan to hand-feed the animals.",
        "They had to machine-wash the cloth.",
        "He opened a rainy-day fund.",
        "That was a bad-faith offer.",
        "We prepared a between-meal snack.",
        "She enjoyed an after-dinner walk.",
        "We took a three-year course.",
        "A six-legged robot moved.",
        "The workers are energy-conscious.",
        "The gate was hand-operated.",
        "We found a stone-lined well.",
        "A paper-lined box arrived.",
        "Our tools are self-contained.",
    ] {
        let found = spelling(text);
        assert!(found.is_empty(), "{text}: {found:?}");
    }

    for text in [
        "We heard a goose-quack.",
        "They will goose-quack.",
        "They built a three-feet wall.",
        "The wall was three-feet.",
        "The claim was goose-chair.",
        "The self-chair broke.",
        "They promoted self-table.",
        "The box was three-sideded.",
        "The room looks blue-hairred.",
        "The cabin was tin-roofedz.",
        "The small parts are nanno-sized.",
        "The box held nano-sizd chips.",
        "We found a nano-chair.",
        "They saw three-feet of snow.",
        "They sold one-quarters of the stock.",
        "They sold three-quarter of the stock.",
        "The hotel was three-stars.",
        "The press was hand-operates.",
        "They admired a goose-quack toy.",
        "They had a between-meals snack.",
        "We found the rainy-chairs sign.",
        "The contract offered three-years coverage.",
        "We saw NaNo-sized chips.",
        "We saw Nano-Sized chips.",
        "We saw three-chair.",
        "She carried a rainy-hour umbrella.",
        "The boxes were paper-lined.",
        "The well was stone-lined.",
    ] {
        let bad = text
            .split_whitespace()
            .find(|w| w.contains('-'))
            .unwrap()
            .trim_end_matches('.');
        let found = spelling(text);
        assert_eq!(found.len(), 1, "{text}: {found:?}");
        assert_eq!(
            (found[0].offset, found[0].length),
            (text.find(bad).unwrap(), bad.len()),
            "{text}: {found:?}"
        );
    }

    // An unknown following noun is independently checked, never
    // absorbed into the modifier or treated as a personal word.
    for (text, bad, good) in [
        ("🙂 We saw a sandy-haired pupppy.", "pupppy", "puppy"),
        (
            "🙂 An electric-powered scooetr arrived.",
            "scooetr",
            "scooter",
        ),
        (
            "🙂 We saw sandy-hiared child.",
            "sandy-hiared",
            "sandy-haired",
        ),
        (
            "🙂 We saw wind-pwoered wheel.",
            "wind-pwoered",
            "wind-powered",
        ),
        (
            "🙂 We saw health-consicous family.",
            "health-consicous",
            "health-conscious",
        ),
        ("🙂 We saw six-sdied box.", "six-sdied", "six-sided"),
        ("🙂 We saw self-digsust.", "self-digsust", "self-disgust"),
        (
            "🙂 We saw three-quatrers of the stock.",
            "three-quatrers",
            "three-quarters",
        ),
        (
            "🙂 We saw solar-powreed lantern.",
            "solar-powreed",
            "solar-powered",
        ),
    ] {
        let found = spelling(text);
        assert_eq!(found.len(), 1, "{text}: {found:?}");
        let issue = &found[0];
        let (prefix, _) = text.split_once(bad).unwrap();
        assert_eq!(
            (issue.offset, issue.length),
            (prefix.encode_utf16().count(), bad.encode_utf16().count()),
            "{text}: {issue:?}"
        );
        assert_eq!(
            issue.replacements.first().map(|r| r.value.as_str()),
            Some(good),
            "{text}: {issue:?}"
        );
        let fixed = text.replace(bad, good);
        let again = spelling(&fixed);
        assert!(again.is_empty(), "{fixed}: {again:?}");
    }
}
