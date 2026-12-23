//! Right-headed productive families. A closed class of stems is needed
//! because the dictionary does not distinguish language adjectives from
//! other relatives, or device parts from ordinary English nouns.
use crate::{Language, Lexicon, Reading};

// Combining stems, not complete pairs. E.g. two inflected adjectives
// joined by a hyphen, or an arbitrary word ending in -о, are not enough.
fn language(stem: &str) -> bool {
    matches!(
        stem,
        "азербайджанск"
            | "английск"
            | "арабск"
            | "армянск"
            | "баскск"
            | "белорусск"
            | "болгарск"
            | "венгерск"
            | "вьетнамск"
            | "греческ"
            | "грузинск"
            | "датск"
            | "исландск"
            | "испанск"
            | "итальянск"
            | "казахск"
            | "китайск"
            | "корейск"
            | "латинск"
            | "латышск"
            | "литовск"
            | "монгольск"
            | "немецк"
            | "нидерландск"
            | "норвежск"
            | "персидск"
            | "польск"
            | "португальск"
            | "румынск"
            | "русск"
            | "сербск"
            | "словацк"
            | "словенск"
            | "татарск"
            | "турецк"
            | "узбекск"
            | "украинск"
            | "финск"
            | "французск"
            | "хорватск"
            | "чешск"
            | "шведск"
            | "эстонск"
            | "японск"
    )
}

fn connector(s: &str) -> Option<&str> {
    match s {
        "англо" => Some("английск"),
        "итало" => Some("итальянск"),
        "франко" => Some("французск"),
        "испано" => Some("испанск"),
        "японо" => Some("японск"),
        _ => s.strip_suffix('о').filter(|stem| language(stem)),
    }
}

fn adjective(lemma: &str, left: &str) -> bool {
    lemma
        .strip_suffix("ий")
        .is_some_and(|stem| stem != left && language(stem))
}

// Allow specific semantic classes of noun adjuncts and their productive
// heads, not free concatenation of any two nouns. The head alone carries
// number. Plural modifiers, verbs and adverbs cannot license a new noun.
pub(crate) fn closed_parts(word: &str) -> Option<(&str, &str)> {
    let base = word.strip_suffix('s').unwrap_or(word);
    let ending = ["head", "guard", "cloth", "frame"]
        .into_iter()
        .find(|s| base.ends_with(s))?;
    let stem = base.strip_suffix(ending)?;
    let licensed = match ending {
        "head" => matches!(
            stem,
            "shower" | "spray" | "sprinkler" | "drill" | "screw" | "hammer"
        ),
        "guard" => matches!(stem, "mouth" | "wrist" | "shin" | "nose"),
        "cloth" => matches!(stem, "dish" | "wash" | "face" | "table"),
        "frame" => matches!(stem, "door" | "bed"),
        _ => false,
    };
    licensed.then(|| (stem, &word[stem.len()..]))
}

// The returned prefix includes the connector. The right-hand dictionary
// query therefore always receives a strictly shorter, non-compound word.
pub(crate) fn parts(lang: Language, word: &str) -> Option<(&str, &str)> {
    match lang {
        Language::English => closed_parts(word),
        Language::Russian => {
            let (prefix, tail) = word.split_once('-')?;
            connector(prefix)?;
            (!tail.contains('-')).then(|| (&word[..prefix.len() + 1], tail))
        }
        Language::Text => None,
    }
}

fn noun(tag: &str) -> bool {
    matches!(tag, "NN" | "NN:UN" | "NN:U")
}

pub(crate) fn head_tag(lang: Language, tag: &str) -> bool {
    match lang {
        Language::English => matches!(tag, "NN" | "NN:UN" | "NNS"),
        Language::Russian => tag.starts_with("ADJ:Posit:"),
        Language::Text => false,
    }
}

// Use only raw dictionary queries here. No recursive analysis of either
// component, no search across arbitrary splits, and no guessed POS.
pub(crate) fn readings(lex: &Lexicon, word: &str) -> Vec<Reading> {
    let Some((prefix, tail)) = parts(lex.lang, word) else {
        return vec![];
    };
    let mut rows = Vec::new();
    if lex.lang == Language::English {
        lex.lookup(prefix, &mut rows);
        if !rows.iter().any(|r| noun(&r.pos) && r.lemma == prefix) {
            return vec![];
        }
        rows.clear();
    }
    lex.lookup(tail, &mut rows);
    rows.retain_mut(|r| {
        if !head_tag(lex.lang, &r.pos) {
            return false;
        }
        if let Some(left) = prefix.strip_suffix('-').and_then(connector) {
            if !adjective(&r.lemma, left) {
                return false;
            }
        } else {
            if r.lemma != tail.strip_suffix('s').unwrap_or(tail) {
                return false;
            }
            // NN:UN permits both count and mass uses of a free-standing
            // head. The licensed device/part is countable (NN ↔ NNS).
            if r.pos == "NN:UN" {
                r.pos = "NN".into();
            }
        }
        r.lemma.insert_str(0, prefix);
        true
    });
    rows
}
