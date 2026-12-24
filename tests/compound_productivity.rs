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
        "Our blue-collar staff joined.",
        "A pale-pink scarf was missing.",
        "Please bring a red-carpet outfit.",
        "She wrote a three-act tragedy.",
        "This is a five-vehicle convoy.",
        "We measured two-factor security.",
        "The five-figure offer stood.",
        "A single-arm lever worked.",
        "A one-leg drill started.",
        "We passed a twin-tower complex.",
        "We expect a double-digit increase.",
        "They built a six-lane bridge.",
        "They gave up a two-nil lead.",
        "They avoided a single-vehicle crash.",
        "Several fourth-graders visited.",
        "A sixth-grader arrived.",
        "The mid-eighteenth century ended.",
        "The late-nineteenth century followed.",
        "We booked the table for seven-thirty.",
        "They recorded year-ago figures.",
        "A century-old instrument rang.",
        "They started a half-day workshop.",
        "The half-siblings arrived.",
        "She wore new flip-flops.",
        "The child got a stern telling-off.",
        "Our sub-branch closed.",
        "A sub-group formed.",
        "The sub-leased property sold.",
        "They tracked a sub-launched missile.",
        "We found a sub-divided room.",
        "Her self-concept changed.",
        "They ordered a microwave-safe tray.",
        "The new tray is dishwasher-safe.",
        "His shirt is paper-thin.",
        "This is a real-life example.",
        "It was a once-popular game.",
        "A once-great stadium closed.",
        "She is the youngest-ever captain.",
        "The lake is ice-capped.",
        "They were ill-prepared.",
        "The driver looks dim-witted.",
        "The panel looks off-center.",
        "The plan seems off-balance.",
        "The display was flat-out amazing.",
        "The dining-room window opened.",
        "We set up a night-vision camera.",
        "A waste-management company closed.",
        "The habitable-zone boundary moved.",
        "An energy-efficiency report appeared.",
        "The soft-drink supplier moved.",
        "The global-warming estimate changed.",
        "The medieval-themed PC game sold.",
        "A once-famous author appeared.",
        "The writer sketched a dragon-king.",
        "We tested the same-day option.",
        "We launched a full-day program.",
        "She saw the once-empty field.",
        "This map appears one-dimensionally.",
        "They used a two-step procedure.",
        "The same-month reports arrived.",
        "The solver worked four-dimensionally.",
        "He thought of the noble-natured.",
        "The researchers tested a water-efficiency measure.",
    ] {
        let found = check(text);
        assert!(found.is_empty(), "{text}: {found:?}");
    }

    let standalone = check("A few ins remain.");
    assert_eq!(standalone.len(), 1);
    assert_eq!((standalone[0].offset, standalone[0].length), (6, 3));

    for (text, expected) in [
        ("A once-popular book vanished.", None),
        ("A one-arm lift is hard.", None),
        ("An once-familiar face appeared.", Some("A")),
        ("An one-arm lift is hard.", Some("A")),
        ("A onerous task awaits.", Some("An")),
    ] {
        let articles = checker
            .check(text, &HashSet::new(), &HashSet::new())
            .unwrap()
            .into_iter()
            .filter(|m| m.rule.id == "EN_A_VS_AN")
            .collect::<Vec<_>>();
        assert_eq!(
            articles.len(),
            usize::from(expected.is_some()),
            "{text}: {articles:?}"
        );
        if let Some(value) = expected {
            assert_eq!(
                (articles[0].offset, articles[0].length),
                (0, text.find(' ').unwrap())
            );
            assert_eq!(articles[0].replacements[0].value, value);
        }
    }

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
        "The five-vehicles convoy stopped.",
        "The three-acts tragedy ended.",
        "A double-digits increase hurt.",
        "A single-arms lever broke.",
        "They used a two-factors key.",
        "She offered a six-lanes bridge.",
        "Set the table for seven-thirty guests.",
        "A six-users rule changed.",
        "They ordered a five-feet cable.",
        "We saw a once-people square.",
        "She drives a once-boats truck.",
        "They reported a years-ago rate.",
        "The banner was pale-pinks.",
        "They counted two-thirty words.",
        "The shirt was papers-thin.",
        "The driver is ill-prepares.",
        "The youngest-evers team won.",
        "The sub-walked dog ran.",
        "The sub-danced show ended.",
        "A sub-flown kite fell.",
        "Her self-chair broke.",
        "The flip-flpos arrived.",
        "A half-days visit ended.",
        "They flew past a third-gradres crowd.",
        "They chose a red-carpets backdrop.",
        "A cleverly-named pet appeared.",
        "A beautifully-decorated room opened.",
        "The papers-thin layer broke.",
        "He bought a thirty-palyer set.",
        "We have a two-factor. Security improved.",
        "They need a two-factor.",
        "We found a two-factos lock.",
        "He thought of the noble-naturred.",
        "They found a third-gradees shirt.",
        "The out-swims device jumped.",
        "He spoke three-emotionally.",
        "She found a pale-pinks scarf.",
        "They found a new lever-armm.",
        "The single-vehiclee crash hurt.",
        "A blue-chairs offer arrived.",
        "The five-feet board was sold.",
        "It was a three-acct drama.",
        "They ordered a two-dept sample.",
        "The six-exp list closed.",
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
        ("mind-bolwing", "mind-blowing", ""),
        ("mind‑bolwing", "mind‑blowing", " display"),
        ("flip-flpos", "flip-flops", ""),
        ("third-gradres", "third-graders", ""),
        ("single-vehcile", "single-vehicle", " crash"),
        ("two-facotr", "two-factor", " system"),
        ("two-afctor", "two-factor", " test"),
        ("three-meber", "three-member", " team"),
        ("seven‑meber", "seven‑member", " panel"),
        ("ice-cappde", "ice-capped", " roof"),
        ("pale-pnik", "pale-pink", " dress"),
        ("once-graet", "once-great", " ship"),
        ("dishwasher-sfae", "dishwasher-safe", " tray"),
        ("seventh-grdaer", "seventh-grader", ""),
        ("youngset-ever", "youngest-ever", " judge"),
        ("three-actt", "three-act", " drama"),
        ("paper-thni", "paper-thin", " layer"),
        ("yera-ago", "year-ago", " estimate"),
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
