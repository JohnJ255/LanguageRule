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
        "The third-story windows opened.",
        "I want a near-perfect speaker.",
        "Even harmless-looking strings can cause trouble.",
        "She ordered her steak medium-rare.",
        "We use gas-discharge lamps.",
        "Anna pepper-sprayed him.",
        "He was a super-hard worker.",
        "They have a love-hate relationship.",
        "I met them twenty-odd years ago.",
        "We made hot-fudge sundaes.",
        "She gave me a come-here look.",
        "Go sleepy-sleep now.",
        "A kindly-looking woman smiled.",
        "They play-fight all day.",
        "He was really out-there.",
        "He found a miles-long and narrow road.",
        "A higher-degree polynomial vanished.",
        "A high-potential student passed.",
        "We use a public-domain song.",
        "His legs were strong and straight-legged.",
        "We held a welcome-home party.",
        "A magic-lantern show began.",
        "We want detail-oriented people.",
        "We are family-oriented.",
        "They disliked the too-cold water.",
        "They wore buffalo-hide coats.",
        "Buy a low-flow faucet.",
        "The mini-bottles broke.",
        "She prefers extra-spicy food.",
        "This is a catch-all for pending cases.",
        "The tinder-dry grass caught fire.",
        "We started a mail-order business.",
        "We hired a mid-level manager.",
        "These are solar-system objects.",
        "She repeated the speech parrot-fashion.",
        "They permit mixed-use buildings here.",
        "Our ethno-religious group met yesterday.",
        "The ball was well-struck and bounced away.",
        "They plan to strip-dance.",
        "He found a higher-paying job.",
        "The second-story balcony cracked.",
        "A seventh-floor apartment opened.",
        "Drop those fifty-odd files.",
        "She stood on a meters-high cliff.",
        "He opted for a lower-paying role.",
        "An unfriendly-looking man waited.",
        "A surprisingly pale and short-legged dog slept.",
        "She used her eight-wheeler.",
        "A customer-oriented plan worked.",
        "A super-fast bicycle arrived.",
        "The window was wide-open.",
        "We bought extra-large shirts.",
        "A mini-concert began.",
        "The well-timed and accurate shot landed.",
        "A quick-thinking student answered.",
        "The socio-economic outlook improved.",
        "He hired a part-time teacher.",
        "She had a better-paying job.",
        "They sell long-distance tickets.",
        "She answered robot-fashion.",
        "We made a custom-order jacket.",
        "We offered a fired-up crowd seats.",
        "We delivered a last-minute order.",
        "He met an old-school teacher.",
        "My sister drove a four-wheeler.",
        "He turned down the high-school job.",
        "He liked the high-school, not college, program.",
        "They made a high-school\nfilm.",
        "She wrote the word \"high-school\".",
        "They saw a science-fiction film.",
        "The bus-stop sign fell.",
        "They arranged a three-county rural survey.",
        "They arranged a three-county\u{a0}rural survey.",
        "She proposed a two-factor unusual mathematical model.",
        "We tested a six-lane  wooden bridge.",
        "A ninth-chapter revision arrived.",
        "The seventeenth-century medical journal survived.",
        "The fourth-season musical episode aired.",
        "We cut a recycled-paper envelope.",
        "They sold a polished-stone outdoor bench.",
        "The team can self-organize.",
        "We need to self-administer the treatment.",
        "An ultra-thin protective layer appeared.",
        "The half-finished wooden fence collapsed.",
        "We ordered the extra-soft cotton sheets.",
        "They studied pseudo-nationalism.",
        "She drew a three-sided triangular sign.",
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
        "They need a fat-screen TV.",
        "We own a three-leggedd stool.",
        "We need three-wheelers bikes.",
        "A third-stories window opened.",
        "Those fifth-faster letters arrived.",
        "A forward-lookingg plan appeared.",
        "He wants a higher-pays job.",
        "The book was family-orient.",
        "We hired a detail-orient editor.",
        "They liked the mid-chair.",
        "It was a super-chairs sale.",
        "A thirty-odds offer came.",
        "We saw a lamp-chair factory.",
        "She was too-chairs.",
        "The red-chair bag sold.",
        "The building was windows-high.",
        "I have an air-window plan.",
        "The knife was stone-soft.",
        "A badly-written report fell.",
        "She took the chair-table.",
        "We had a milk-cake party.",
        "The girl was slowly-looking at a bird.",
        "The well-chair shop closed.",
        "We made a caterpillar-chair.",
        "The park was fast-painted.",
        "They visited a high-school.",
        "He ate five-chair.",
        "A seven-days guarantee was offered.",
        "I ran miles-long.",
        "They traveled for miles-long.",
        "They preferred the solar-systems effect.",
        "A three-county rural. Survey teams arrived.",
        "A three-county rural, survey teams arrived.",
        "They proposed a three-county rural\nsurvey.",
        "They chose a three-county rural and urban survey.",
        "They planned a three-county rural in winter.",
        "They announced a three-county unusual rural wooden structure.",
        "Another three-countty rural survey opened.",
        "They mapped a three-counties rural district.",
        "They prepared an eighth-chapters revision.",
        "They published a ninth-faster estimate.",
        "They visited a ninth-chapter.",
        "A recycled-papper envelope vanished.",
        "They sold a polished-stones outdoor bench.",
        "They can self-chair.",
        "She has to self-organizze.",
        "The ultra-tables arrived.",
        "The completely-unusual wooden bridge collapsed.",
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

    // The dictionary exception must respect the disabled rule and
    // personal vocabulary even with a nonbreaking hyphen.
    for (disabled, words) in [
        (HashSet::from(["MORFOLOGIK_RULE_EN_US"]), HashSet::new()),
        (HashSet::new(), HashSet::from(["high-school".to_string()])),
    ] {
        let hits = checker
            .check("They visited a high‑school.", &disabled, &words)
            .unwrap();
        assert!(!hits.iter().any(|h| h.rule.id == "MORFOLOGIK_RULE_EN_US"));
    }

    // A grammatical number change and an open compound need not be
    // plausible neighbors in the spelling graph. Check the selected
    // occurrence, UTF-16 offsets and stability after applying the fix.
    for (left, wrong, right, end) in [
        ("They visited a ", "high‑school", "high school", "."),
        (
            "I need a ",
            "politically-motivated",
            "politically motivated",
            " reply.",
        ),
        (
            "They nursed a ",
            "recently-recovered",
            "recently recovered",
            " sprained ankle.",
        ),
        ("We want ", "freshly-brewed", "freshly brewed", " coffee."),
        ("We need a ", "three-days", "three-day", " course."),
        ("He drove a ", "five-vehicles", "five-vehicle", " convoy."),
        ("We planned a ", "two‑weeks", "two‑week", " trip."),
        ("They built a ", "five-feet", "five-foot", " wall."),
        ("We took the ", "flash-drive", "flash drive", " from him."),
        ("I marked two ", "bus-stops", "bus stops", " nearby."),
        ("I enjoy ", "science-fiction", "science fiction", "."),
        ("We argued about ", "middle-school", "middle school", "."),
        (
            "The ",
            "family-orietned",
            "family-oriented",
            " guide arrived.",
        ),
        ("We tested a ", "ground-bsed", "ground-based", " system."),
        ("They chose a ", "water‑bsed", "water‑based", " paint."),
        ("She used a ", "battery-powred", "battery-powered", " tool."),
        (
            "They read the ",
            "student-focsed",
            "student-focused",
            " report.",
        ),
        ("The ", "hihger-paying", "higher-paying", " job opened."),
        (
            "They planned a ",
            "three-counties",
            "three-county",
            " rural survey.",
        ),
        (
            "We changed the ",
            "ninth-chapters",
            "ninth-chapter",
            " revision.",
        ),
        ("He designed a ", "two‑lanes", "two‑lane", " wooden bridge."),
        (
            "He found an ",
            "extremely-unusual",
            "extremely unusual",
            " object.",
        ),
    ] {
        let text = format!("🙂 {left}{wrong}{end}");
        let errors = check(&text);
        assert_eq!(errors.len(), 1, "{text}: {errors:?}");
        let m = &errors[0];
        assert_eq!(
            (m.offset, m.length),
            (
                3 + left.encode_utf16().count(),
                wrong.encode_utf16().count()
            ),
            "{text}"
        );
        assert_eq!(
            m.replacements.first().map(|v| v.value.as_str()),
            Some(right),
            "{text}: {m:?}"
        );
        let fixed = text.replace(wrong, right);
        assert!(check(&fixed).is_empty(), "{fixed}");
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
