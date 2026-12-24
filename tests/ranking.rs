use languagerule::Packs;
use std::{env, path::Path};

#[test]
fn internal_omissions_respect_case_number_and_stronger_competing_edits() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&root);
    let packs = Packs::load(root, &root.join("languages"), Some("en"), false).unwrap();
    let check = |s: &str| {
        packs
            .by_code("en")
            .unwrap()
            .checker
            .as_ref()
            .unwrap()
            .check(s, &Default::default(), &Default::default())
            .unwrap()
    };
    for (before, bad, good, after) in [
        ("They flew to ", "Fance", "France", " overnight."),
        ("🙂 We stopped in ", "Eypt", "Egypt", " for lunch."),
        ("We stayed in ", "Veice", "Venice", " until April."),
        ("A ", "scool", "school", " near the river closed."),
        ("A ", "litle", "little", " window opened."),
        ("He brought a ", "litle", "little", " gift."),
        ("We took a ", "fliht", "flight", " to the city."),
        ("Their ", "siht", "sight", " improved."),
        ("They saw a ", "briht", "bright", " flash."),
        ("The ", "eigth", "eight", " lamps were lit."),
        ("Two ", "projecs", "projects", " are ready."),
        ("They had several ", "projecs", "projects", " in mind."),
        ("The ", "senoir", "senior", " staff stayed."),
        ("They could ", "tke", "take", " it."),
        ("It ", "loks", "looks", " like rain."),
        ("A ", "smal", "small", " part broke."),
    ] {
        let input = format!("{before}{bad}{after}");
        let hits = check(&input);
        let pos = before.encode_utf16().count();
        let hit = hits
            .iter()
            .find(|h| h.rule.id == "MORFOLOGIK_RULE_EN_US" && h.offset == pos)
            .unwrap_or_else(|| panic!("{input}: {hits:?}"));
        assert_eq!(hit.length, bad.len());
        assert_eq!(
            hit.replacements.first().map(|r| r.value.as_str()),
            Some(good),
            "{input}: {hit:?}"
        );
        assert!(check(&format!("{before}{good}{after}"))
            .iter()
            .all(|m| m.offset != pos || m.rule.id != "MORFOLOGIK_RULE_EN_US"));
    }
}
