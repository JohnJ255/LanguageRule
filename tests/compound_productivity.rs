use languagerule::{Checker, Language, Lexicon};
use std::{collections::HashSet, path::Path, sync::Arc};

#[test]
fn independent_compound_evidence_survives_inflection_without_licensing_random_pairs() {
    let data = std::env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let checker = Checker::load(
        root,
        Arc::new(Lexicon::load(root, Language::English).unwrap()),
    )
    .unwrap();
    let check = |text: &str| {
        checker
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap()
            .into_iter()
            .filter(|m| m.rule.id == "MORFOLOGIK_RULE_EN_US")
            .collect::<Vec<_>>()
    };
    for text in [
        "The team performed thirty press-ups.",
        "We ordered two pull-ups.",
        "These look like knock-offs.",
        "They bought a few trade-ins.",
        "They chose two drive-ins.",
        "The porch is members-only.",
        "This is a cash-only store.",
        "A workers-only entrance remained open.",
        "The handbook is beginner-friendly.",
        "The job was stress-inducing.",
        "Their instructions were time-consuming.",
        "The view was awe-inspiring.",
        "We measured the fourth-largest population.",
        "This is the third-fastest runner.",
        "We saw a fifth-highest score.",
        "These are the most-requested Italian songs.",
        "This was the best-attended outdoor event.",
        "We ordered two wide-leg suits.",
        "They tracked a long-period comet.",
        "A narrow-neck bottle fell.",
        "She kept a low-budget studio.",
        "The carpenter needs a wire-cutter.",
        "The two wood-cutters returned.",
        "The metal-polishers stopped.",
        "We hired a boat-builder.",
        "The branch manager met two loan-brokers.",
        "The bird has a copper-hued breast.",
        "The water was sky-blue.",
        "We found a ruby-red stone.",
        "They saw a quasi-legal contract.",
        "We examined a pseudo-scientific theory.",
        "This is a semi-automatic tool.",
        "They worked in a post-industrial district.",
        "The pre-election survey was ready.",
        "The non-profit group left.",
        "The report discusses data-mining.",
        "The course covers contract-drafting.",
        "Both teams discussed waste-recycling.",
        "They speed-walked along the path.",
        "We hand-washed the linen.",
        "She bottle-fed the lambs.",
        "They steam-cleaned the carpet.",
        "I packed two travel-sized bottles.",
        "The tea was piping-hot.",
    ] {
        let found = check(text);
        assert!(found.is_empty(), "{text}: {found:?}");
    }

    let standalone = check("A few ins remain.");
    assert_eq!(standalone.len(), 1);
    assert_eq!((standalone[0].offset, standalone[0].length), (6, 3));

    for text in [
        "They performed thirty prress-ups.",
        "They took a few stake-ins.",
        "They performed thirty press-upps.",
        "They bought several users-offs.",
        "The better-ups left.",
        "The further-ups left.",
        "They saw a spare kncok-off.",
        "She wired a girls-hat.",
        "A quickly-designed house stood there.",
        "They used a fifth-faster runner.",
        "The third-faster unit broke.",
        "They used a four-largest set.",
        "The cabinet has wide-legs panels.",
        "We found a narrow-necks bottle.",
        "A wide-legg chair broke.",
        "The cup was glass-greenishh.",
        "A white-chair room appeared.",
        "She placed a wire-cuttre there.",
        "The wires-cutter broke.",
        "The pilot owns an iron-winter.",
        "The data-mines closed.",
        "The clerk was contract-drafted.",
        "They bread-walked a block.",
        "She quickly-washed the cloth.",
        "The co-workerx arrived.",
        "He planned a quasi-travelleds tour.",
        "A non-colour label fell.",
        "The north-floors extension collapsed.",
        "They counted six-singers here.",
        "She chose a narrow-neck. Bottle sizes varied.",
    ] {
        let word = text
            .split_whitespace()
            .find(|w| w.contains('-'))
            .unwrap()
            .trim_end_matches('.');
        let errors = check(text);
        assert_eq!(errors.len(), 1, "{text}: {errors:?}");
        assert_eq!(
            (errors[0].offset, errors[0].length),
            (text.find(word).unwrap(), word.len()),
            "{text}: {errors:?}"
        );
    }

    for (mistake, fixed, context) in [
        ("wire-ctuter", "wire-cutter", ""),
        ("boat-buliders", "boat-builders", ""),
        ("third-fatsest", "third-fastest", " runner"),
        ("pre-eleciton", "pre-election", " debate"),
        ("members‑olny", "members‑only", " door"),
        ("stress-inducign", "stress-inducing", " job"),
        ("moss-coverd", "moss-covered", " wall"),
        ("sand-coverd", "sand-covered", " bench"),
    ] {
        let prefix = "🙂 We saw the ";
        let text = format!("{prefix}{mistake}{context}.");
        let errors = check(&text);
        assert_eq!(errors.len(), 1, "{text}: {errors:?}");
        let error = &errors[0];
        assert_eq!(
            (error.offset, error.length),
            (
                prefix.encode_utf16().count(),
                mistake.encode_utf16().count()
            )
        );
        assert_eq!(
            error.replacements.first().map(|v| v.value.as_str()),
            Some(fixed),
            "{text}: {errors:?}"
        );
        assert!(
            check(&text.replace(mistake, fixed)).is_empty(),
            "{text}: {errors:?}"
        );
    }
}
