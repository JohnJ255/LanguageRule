//! Independent positive pairs: both readings must exist before context,
//! both must be selected in turn, neither sentence should need correction.
use languagerule::{tokenize, Pack, Packs};
use std::{env, path::Path};

type Example = (&'static str, &'static str, &'static str);

fn contrast(pack: &Pack, word: &str, a: Example, b: Example) {
    let raw = pack.lexicon.analyze(word);
    let checker = pack.checker.as_ref().unwrap();
    assert_ne!((a.1, a.2), (b.1, b.2), "{word}");
    for (text, lemma, pos) in [a, b] {
        assert!(
            raw.iter().any(|r| r.lemma == lemma && r.pos == pos),
            "{word} lacks {lemma}/{pos}: {raw:?}"
        );
        let tokens = tokenize(&pack.lexicon, text);
        let t = tokens.iter().find(|t| t.raw == word).unwrap();
        assert_eq!(t.original_readings(), raw, "{text}");
        assert_eq!(t.readings.len(), 1, "{text}: {t:?}");
        let selected = &t.readings[0];
        assert_eq!(
            (selected.lemma.as_str(), selected.pos.as_str()),
            (lemma, pos),
            "{text}"
        );
        let hits = checker
            .check(text, &Default::default(), &Default::default())
            .unwrap();
        assert!(hits.is_empty(), "{text}: {hits:?}");
    }
    assert_eq!(pack.lexicon.analyze(word), raw);
}

#[test]
fn homographs_change_reading_without_new_diagnostics_or_lost_dictionary_entries() {
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&root);
    let packs = Packs::load(root, &root.join("languages"), None, false).unwrap();
    let ru = packs.by_code("ru").unwrap();
    contrast(
        ru,
        "мыла",
        ("Она мыла ступени.", "мыть", "VB:Past:TRANS:IMPFV:Fem"),
        (
            "От душистого мыла осталась крошка.",
            "мыло",
            "NN:Inanim:Neut:Sin:R",
        ),
    );
    contrast(
        ru,
        "ели",
        ("Они ели варенье.", "есть", "VB:Past:TRANS:IMPFV:PL"),
        (
            "Возле высокой ели росли грибы.",
            "ель",
            "NN:Inanim:Fem:Sin:R",
        ),
    );
    contrast(
        ru,
        "покрывала",
        (
            "Она покрывала карту лаком.",
            "покрывать",
            "VB:Past:TRANS:IMPFV:Fem",
        ),
        (
            "Для нового покрывала выбрали лён.",
            "покрывало",
            "NN:Inanim:Neut:Sin:R",
        ),
    );
    contrast(
        ru,
        "правила",
        ("Она правила статью.", "править", "VB:Past:TRANS:IMPFV:Fem"),
        (
            "Без ясного правила трудно спорить.",
            "правило",
            "NN:Inanim:Neut:Sin:R",
        ),
    );
    contrast(
        ru,
        "точила",
        ("Она точила лезвие.", "точить", "VB:Past:TRANS:IMPFV:Fem"),
        (
            "От старого точила летели искры.",
            "точило",
            "NN:Inanim:Neut:Sin:R",
        ),
    );
    contrast(
        ru,
        "жала",
        ("Она жала руку соседу.", "жать", "VB:Past:TRANS:IMPFV:Fem"),
        (
            "От ядовитого жала спасла ткань.",
            "жало",
            "NN:Inanim:Neut:Sin:R",
        ),
    );
    contrast(
        ru,
        "крыла",
        (
            "Она крыла сарай железом.",
            "крыть",
            "VB:Past:TRANS:IMPFV:Fem",
        ),
        (
            "Без правого крыла самолёт не взлетит.",
            "крыло",
            "NN:Inanim:Neut:Sin:R",
        ),
    );
    contrast(
        ru,
        "начала",
        ("Она начала рассказ.", "начать", "VB:Past:TRANS:PFV:Fem"),
        (
            "Для удачного начала хватило одной фразы.",
            "начало",
            "NN:Inanim:Neut:Sin:R",
        ),
    );
    contrast(
        ru,
        "дали",
        ("Они дали сигнал.", "дать", "VB:Past:TRANS:PFV:PL"),
        (
            "Из туманной дали донёсся гудок.",
            "даль",
            "NN:Inanim:Fem:Sin:R",
        ),
    );
    contrast(
        ru,
        "рыла",
        ("Она рыла канаву.", "рыть", "VB:Past:TRANS:IMPFV:Fem"),
        (
            "Из широкого рыла вырвался пар.",
            "рыло",
            "NN:Inanim:Neut:Sin:R",
        ),
    );
    contrast(
        ru,
        "села",
        ("Она села рисовать.", "сесть", "VB:Past:INTR:PFV:Fem"),
        (
            "Из дальнего села приехал брат.",
            "село",
            "NN:Inanim:Neut:Sin:R",
        ),
    );
    contrast(
        ru,
        "печи",
        ("Пёс подошёл к печи.", "печь", "NN:Inanim:Fem:Sin:D"),
        ("Из печи вырвалась искра.", "печь", "NN:Inanim:Fem:Sin:R"),
    );

    let en = packs.by_code("en").unwrap();
    contrast(
        en,
        "found",
        ("We had just found a second entrance.", "find", "VBN"),
        ("They will found a music school.", "found", "VB"),
    );
    contrast(
        en,
        "read",
        ("She has already read the diary.", "read", "VBN"),
        ("You can read this aloud.", "read", "VB"),
    );
    contrast(
        en,
        "book",
        ("We can book a cabin.", "book", "VB"),
        ("My book fell open.", "book", "NN"),
    );
    contrast(
        en,
        "watch",
        ("They may watch the rehearsal.", "watch", "VB"),
        ("The watch stopped at noon.", "watch", "NN:UN"),
    );
    contrast(
        en,
        "paint",
        ("I could paint the stool blue.", "paint", "VB"),
        ("The paint smelled odd.", "paint", "NN:U"),
    );
    contrast(
        en,
        "plant",
        ("She will plant a cherry tree.", "plant", "VB"),
        ("Our plant needs more sunlight.", "plant", "NN:UN"),
    );
    contrast(
        en,
        "lock",
        ("I must lock the gate.", "lock", "VB"),
        ("The lock was frozen.", "lock", "NN:UN"),
    );
    contrast(
        en,
        "ring",
        ("She will ring the bell.", "ring", "VB"),
        ("A ring glittered in the sand.", "ring", "NN"),
    );
    contrast(
        en,
        "cut",
        ("We have already cut the cake.", "cut", "VBN"),
        ("They can cut the cloth.", "cut", "VB"),
    );
    contrast(
        en,
        "set",
        ("The crew had finally set a date.", "set", "VBN"),
        ("You could set the table.", "set", "VB"),
    );
    contrast(
        en,
        "called",
        ("My oldest clients called.", "call", "VBD"),
        ("They have just called again.", "call", "VBN"),
    );
    contrast(
        en,
        "moved",
        ("Our youngest cousins moved.", "move", "VBD"),
        ("They have recently moved upstairs.", "move", "VBN"),
    );

    // These are deliberately interrupted token windows, not proofreading
    // inputs. The fragment after the break must retain both possibilities.
    for (pack, form, fragment) in [
        (ru, "мыла", "Она\n\nмыла ступени."),
        (ru, "ели", "Они. ели варенье."),
        (ru, "крыла", "От золотого, крыла."),
        (ru, "покрывала", "Из пыльного\n\nпокрывала вырвался пух."),
        (en, "watch", "They may\n\nwatch the rehearsal."),
        (en, "found", "They had just, found a gate."),
        (en, "book", "We will\n\nbook a cabin."),
        (en, "moved", "Our youngest cousins. moved."),
    ] {
        let tokens = tokenize(&pack.lexicon, fragment);
        let t = tokens.iter().find(|t| t.raw == form).unwrap();
        assert_eq!(t.readings, pack.lexicon.analyze(form), "{fragment}");
    }
}
