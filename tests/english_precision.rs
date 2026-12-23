use languagerule::{Checker, Language, Lexicon};
use std::{collections::HashSet, path::Path, sync::Arc};

#[test]
fn spelling_exceptions_require_local_evidence_and_preserve_nearby_errors() {
    let root = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let data = Path::new(&root);
    let lex = Arc::new(Lexicon::load(data, Language::English).unwrap());
    let engine = Checker::load(data, lex).unwrap();
    let alerts = |text: &str| {
        engine
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap()
            .into_iter()
            .filter(|m| m.rule.id == "MORFOLOGIK_RULE_EN_US")
            .map(|m| (m.offset, m.length))
            .collect::<Vec<_>>()
    };
    for text in [
        "We met François Cazeneuve.",
        "Annie Záhradník came back.",
        "We saw Dr. Vörfáló.",
        "Ada C. Norvandar came back.",
        "Maël K. Smith arrived.",
        "Élodie B. Marceau called us.",
        "Márton B. Fekete arrived. We thanked Márton B. Fekete.",
        "Márton C. Varga arrived. Our host thanked Márton.",
        "Björk smiled. We spoke with Björk.",
        "We thanked Lúcia. Lúcia baked a cake.",
        "Dvořáková and her colleagues left. We invited Dvořáková.",
        "The Quantum Voltage Test Exchange (QVTE) closed.",
        "The QVTE (Quantum Voltage Test Exchange) opened.",
        "The Quantum Vault for Testing Xenon (QVTX) opened.",
        "The Coastal Lantern Survey Group (CLSG) met. The CLSG reported today.",
        "The QVTE (Quantum Voltage Test Exchange) closed. QVTE moved abroad.",
        "The California-based firm won a prize.",
        "A Texas‑trained surgeon joined the Nevada-based team.",
        "They chose an Oregon-born director.",
        "The Madrid-Lisbon connection is new.",
        "We met Helen Parker-Jackson.",
        "Use the Danish-Italian dictionary.",
        "This is Thompson-Jackson's book.",
        "They discussed the pre-Shakespeare era.",
        "The salt-resistant panel passed.",
        "The wheat‑free cookies vanished.",
        "We used a twelve-mile path.",
        "Please use the large-print edition.",
        "We chose a low-contrast panel.",
        "A once-weekly dose helps.",
        "A twice-monthly class met here.",
        "We started a city-wide search.",
        "An industry-wide survey revealed the problem.",
        "We walked along a tree-lined path.",
        "We ordered a three-layer cake.",
        "The Spanish-language station moved.",
        "Dr. Norvandar's notes vanished.",
        "We found Anne Pellorlyn’s notebook.",
    ] {
        assert_eq!(alerts(text), [], "{text}");
    }
    for (text, error) in [
        ("🙂 Annie Záhradník signed it Záhradník.", "Záhradník"),
        ("Ada M. Smiith left early.", "Smiith"),
        ("Smiith C. Jackson arrived.", "Smiith"),
        ("Márton C. Smih arrived. We invited Márton.", "Smih"),
        ("Björk smiled.", "Björk"),
        ("Lúcia baked a cake.", "Lúcia"),
        (
            "We thanked Lúcia. Lúcia baked a cake. I wrote Lúcia.",
            "Lúcia",
        ),
        ("We ordered a three-layers cake.", "three-layers"),
        ("The tree-lined path was tree-lined.", "tree-lined"),
        ("We walked along a tree-lnied path.", "tree-lnied"),
        (
            "The high-contrast chart lacked high-contrast.",
            "high-contrast",
        ),
        (
            "The twice-monthly meeting was twice-monthly.",
            "twice-monthly",
        ),
        ("A yearly-monthly fee.", "yearly-monthly"),
        ("An Italy-language course.", "Italy-language"),
        ("We chose a high-contarst panel.", "high-contarst"),
        ("We met Maël. K. Smith arrived.", "Maël"),
        ("The CLSG reported today.", "CLSG"),
        ("Regional Quantum Voltage Test Exchange (QVTE) met.", "QVTE"),
        (
            "The Quantum Voltage Test Exchange (QVTE) met. The QVTX reported today.",
            "QVTX",
        ),
        ("We used a large-prnit edition.", "large-prnit"),
        ("A short-tern loan was approved.", "short-tern"),
        ("The large-language model has data.", "large-language"),
        ("The large-print guide uses large-print.", "large-print"),
        ("The C. Norvandar arrived.", "Norvandar"),
        ("We met Annie. Záhradník arrived.", "Záhradník"),
        ("The Quantum Voltage Test Exchange (QVTX) closed.", "QVTX"),
        ("The QVTX (Quantum Voltage Test Exchange) opened.", "QVTX"),
        ("We met Annie Záhr\u{430}dník.", "Záhr\u{430}dník"), // mixed Cyrillic and Latin
        (
            "We tested the Quantum Voltage Test Exchange (QXVT).",
            "QXVT",
        ),
        (
            "The Quantum Voltage Test Exchange (QVTE) replaced QVTE.",
            "QVTE",
        ),
        ("The QVTX (Quantum Voltage Test Exchange closed.", "QVTX"),
        (
            "The California-based team wrote California-based.",
            "California-based",
        ),
        ("The Britian-based firm moved.", "Britian-based"),
        ("The Texas-trianed surgeon left.", "Texas-trianed"),
        ("The Oregon-barn director left.", "Oregon-barn"),
        ("The Seattle-Lnodon flight took off.", "Seattle-Lnodon"),
        ("A pre-Shakespare manuscript.", "pre-Shakespare"),
        ("A salt-resistnat panel arrived.", "salt-resistnat"),
        ("They proposed a three-days course.", "three-days"),
        ("The honey-milk mix sold well.", "honey-milk"),
        ("A wheat-free recipe needs wheat-free.", "wheat-free"),
        ("Dr. Norvandar's notes were not Norvandar's.", "Norvandar's"),
        ("We found Pellorlyn’s notebook.", "Pellorlyn’s"),
    ] {
        let (prefix, _) = text.rsplit_once(error).unwrap();
        assert_eq!(
            alerts(text),
            [(prefix.encode_utf16().count(), error.encode_utf16().count())],
            "{text}"
        );
    }
    for (bad, good) in [("Smiith's", "Smith's"), ("Smiith’s", "Smith’s")] {
        let text = format!("Dr. {bad} notes vanished.");
        let hits = engine
            .check(&text, &HashSet::new(), &HashSet::new())
            .unwrap();
        let spelling = hits
            .iter()
            .find(|h| h.rule.id == "MORFOLOGIK_RULE_EN_US")
            .unwrap();
        assert_eq!(spelling.replacements[0].value, good);
    }
}
