use languagerule::{Checker, Language, Lexicon};
use std::{collections::HashSet, path::Path, sync::Arc};

#[test]
fn english_compounds_require_matching_roles_and_preserve_local_repairs() {
    let data = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let checker = Checker::load(
        root,
        Arc::new(Lexicon::load(root, Language::English).unwrap()),
    )
    .unwrap();
    let spell = "MORFOLOGIK_RULE_EN_US";
    let issues = |text: &str| {
        checker
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap()
            .into_iter()
            .filter(|m| {
                matches!(
                    m.rule.id.as_str(),
                    "MORFOLOGIK_RULE_EN_US" | "MISSING_HYPHEN"
                )
            })
            .collect::<Vec<_>>()
    };
    for text in [
        "They rented a four-room apartment.",
        "The nurse wore a full-body suit.",
        "Her hair was shoulder-length before the cut.",
        "A sea-facing balcony overlooks the beach.",
        "The baby had flu-like symptoms.",
        "The river is mirror-like.",
        "The players felt well-rested.",
        "She teaches self-care and self-discipline.",
        "They moved in the mid-seventies.",
        "The last exhibit is a must-see.",
        "The old theater had front-row tickets.",
        "The price reached a three-year high.",
        "Unemployment fell to a five-year low after the vote.",
        "A late-night call woke us.",
        "A low-income family moved here.",
        "The oil-dependent industry shrank.",
        "We tried whole-grain bread.",
        "Two city-states signed a treaty.",
        "She studies the nation-state.",
        "A singer-songwriter performed here.",
        "We invited three actor-directors.",
        "The Governor-General spoke.",
        "The governors-general met.",
        "We planned a five-country tour.",
        "He drew a six-continent map.",
        "A north-south route reopened.",
        "She designed a mirror-type device.",
        "The paints are blue-green.",
        "She wore a lavender-blue dress.",
        "We left at six-thirty.",
        "He wrote a five-four time signature.",
        "They returned to the drive-thru.",
        "We bought a twelve-pack of soda.",
        "They had a falling-out.",
        "Students may self-censor.",
        "They discussed self-discovery.",
        "They took an early-spring walk.",
        "I know how mean-spirited he can be.",
        "The photo was full-sized.",
        "This program is test-optional.",
        "They adopted a three-strike rule.",
        "He scored a ten-strike.",
        "The old car was tricked-out.",
    ] {
        let found = issues(text);
        assert!(found.is_empty(), "{text}: {found:?}");
    }
    for (text, word) in [
        ("🙂 A five-rooms hotel.", "five-rooms"),
        ("We have another sea-faicng room.", "sea-faicng"),
        ("The dish was self-chair.", "self-chair"),
        ("They promote self-disipline.", "self-disipline"),
        ("The concert had a front-roww guest.", "front-roww"),
        ("They were well-restted.", "well-restted"),
        ("A front-row guest asked for front-row.", "front-row"),
        ("We met a thrity-year-old farmer.", "thrity-year-old"),
        ("Try the top-of-the-lnie model.", "top-of-the-lnie"),
        (
            "She ordered a four-room. Apartment listings followed.",
            "four-room",
        ),
        ("Our dog wore a honey-milk collar.", "honey-milk"),
        ("The state-city declined.", "state-city"),
        ("A cat-state moved.", "cat-state"),
        ("A five-countries treaty failed.", "five-countries"),
        ("They met two governors-generals.", "governors-generals"),
        ("The singers-songwriters arrived.", "singers-songwriters"),
        ("A two-thrity meeting began.", "two-thrity"),
        ("A bluue-green flag fell.", "bluue-green"),
        (
            "We left at six-thirty and counted six-thirty words.",
            "six-thirty",
        ),
        ("A five-country tour needs five-country.", "five-country"),
        ("A two-county\nmap arrived.", "two-county"),
        ("An eight-packs package fell.", "eight-packs"),
        ("She counted a five-strike.", "five-strike"),
        ("The car was trciked-out.", "trciked-out"),
    ] {
        let found = issues(text);
        let (prefix, _) = text.rsplit_once(word).unwrap();
        assert_eq!(found.len(), 1, "{text}: {found:?}");
        assert_eq!(
            (found[0].offset, found[0].length),
            (prefix.encode_utf16().count(), word.len()),
            "{text}"
        );
    }
    for (word, good, end) in [
        ("carefully-tested", "carefully tested", " engines"),
        ("six-hundred", "six hundred", " guests"),
        ("top-of the-line", "top-of-the-line", " tools"),
        ("state-of the-art", "state-of-the-art", " equipment"),
        ("lemon‑flavour", "lemon‑flavor", " cookies"),
        ("thirty-year old", "thirty-year-old", " carpenter"),
        ("singer-sognwriter", "singer-songwriter", ""),
        ("actro-director", "actor-director", ""),
        ("city-staet", "city-state", ""),
        ("Governor-Genreal", "Governor-General", ""),
        ("Govrenor‑General", "Governor‑General", ""),
    ] {
        let prefix = if word.ends_with(" old") {
            "🙂 We saw a "
        } else {
            "🙂 We saw "
        };
        let text = format!("{prefix}{word}{end}.");
        let found = issues(&text);
        assert_eq!(found.len(), 1, "{text}: {found:?}");
        let issue = &found[0];
        assert_eq!(
            (issue.offset, issue.length),
            (prefix.encode_utf16().count(), word.encode_utf16().count()),
            "{text}"
        );
        assert_eq!(
            issue.replacements.first().map(|r| r.value.as_str()),
            Some(good),
            "{text}: {issue:?}"
        );
        let fixed = format!("{prefix}{good}{end}.");
        let again = issues(&fixed);
        assert!(again.is_empty(), "{fixed}: {again:?}");
        if issue.rule.id == spell {
            let disabled = checker
                .check(&text, &HashSet::from([spell]), &HashSet::new())
                .unwrap();
            assert!(disabled.iter().all(|h| h.rule.id != spell));
            let personal = HashSet::from([word.split_whitespace().last().unwrap().to_string()]);
            let excluded = checker.check(&text, &HashSet::new(), &personal).unwrap();
            assert!(excluded
                .iter()
                .all(|h| h.rule.id != spell || h.length < issue.length));
        }
    }
}
