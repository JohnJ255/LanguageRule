//! Metamorphic checks on development data, independent of the blind split.
use languagerule::{CheckLevel, Packs, WordChoice, YoPolicy};
use std::{collections::HashSet, env, path::Path};

#[test]
fn evidence_is_local_to_the_requested_word_and_does_not_leak_across_quotes_or_lines() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), None, false).unwrap();
    for line in include_str!("ridge.tsv")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let (lang, template) = line.split_once('\t').unwrap();
        let (before, rest) = template.split_once('[').unwrap();
        let (pair, after) = rest.split_once(']').unwrap();
        let (source, target) = pair.split_once('|').unwrap();
        let checker = packs.by_code(lang).unwrap().checker.as_ref().unwrap();
        let check = |prefix: &str, suffix: &str, personal: &HashSet<String>| {
            let text = format!("{prefix}{source}{suffix}");
            let matches = checker
                .check_with_word_choice(
                    &text,
                    &HashSet::new(),
                    personal,
                    YoPolicy::Optional,
                    CheckLevel::Default,
                    WordChoice::Strict,
                )
                .unwrap();
            let mut selected = matches.iter().filter(|m| {
                m.rule.category.id == "WORD_CHOICE" && m.offset == prefix.encode_utf16().count()
            });
            let hit = selected.next();
            if let Some(m) = hit {
                assert_eq!(m.length, source.encode_utf16().count(), "{text}");
                assert_eq!(m.replacements[0].value, target, "{text}");
                assert!(selected.next().is_none());
            }
            hit.is_some()
        };
        let empty = HashSet::new();
        let original = check(before, after, &empty);
        let padded = |s: &str| s.replace(' ', "\u{a0}");
        assert_eq!(
            check(&padded(before), &padded(after), &empty),
            original,
            "{line}"
        );
        assert!(
            !check(before, after, &HashSet::from([source.to_owned()])),
            "{line}"
        );
        for (l, r) in [("«", "»"), ("“", "”"), ("\n", "\n"), ("\n\n", "\n\n")] {
            assert!(
                !check(&format!("{before}{l}"), &format!("{r}{after}"), &empty),
                "{line}"
            );
        }
    }
}
