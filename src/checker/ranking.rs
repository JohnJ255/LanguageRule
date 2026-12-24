//! Refine the dictionary order only at a local syntactic slot. Ranking cannot
//! turn an accepted word into a warning, or drop a valid alternative.
use super::{Lexicon, Token};

mod omission;
pub(super) use omission::english as prefer_interior;

enum Slot {
    Subject(&'static str, &'static str),
    Case(&'static str),
    Modal,
    Participle,
    Predicate(bool, bool),
    Noun(bool),
}

fn russian(left: &Token) -> Option<Slot> {
    let subject = match left.lower.as_str() {
        "я" => ("Sin", ":Sin:P1"),
        "ты" => ("Sin", ":Sin:P2"),
        "она" => ("Fem", ":Sin:P3"),
        "он" => ("Masc", ":Sin:P3"),
        "оно" => ("Neut", ":Sin:P3"),
        "мы" => ("PL", ":PL:P1"),
        "вы" => ("PL", ":PL:P2"),
        "они" => ("PL", ":PL:P3"),
        "без" | "для" | "из" | "от" | "около" | "после" => {
            return Some(Slot::Case(":R"))
        }
        "к" | "ко" => return Some(Slot::Case(":D")),
        "над" | "перед" => return Some(Slot::Case(":T")),
        _ => {
            // An unambiguous nominative noun can also constrain the
            // following predicate. Avoid genitives, adverbs and homonyms.
            let mut tags = left.original_readings().iter().map(|r| r.pos.as_str());
            let tag = tags.next()?;
            if !tag.starts_with("NN:") || !tag.ends_with(":Nom") || !tags.all(|t| t == tag) {
                return None;
            }
            if tag.contains(":PL:") {
                ("PL", ":PL:P3")
            } else if tag.contains(":Fem:") {
                ("Fem", ":Sin:P3")
            } else if tag.contains(":Masc:") {
                ("Masc", ":Sin:P3")
            } else {
                return None;
            }
        }
    };
    Some(Slot::Subject(subject.0, subject.1))
}

fn english(left: &Token, right: Option<&Token>) -> Option<Slot> {
    match left.lower.as_str() {
        "can" | "could" | "would" | "should" | "must" | "will" | "might" => Some(Slot::Modal),
        "has" | "have" | "had" => Some(Slot::Participle),
        "a" | "an" => Some(Slot::Noun(false)),
        "these" | "those" => Some(Slot::Noun(true)),
        "i" | "you" | "we" | "they" | "she" | "he" | "it" | "this" | "that" => {
            let third = matches!(left.lower.as_str(), "he" | "she" | "it" | "this" | "that");
            if matches!(left.lower.as_str(), "this" | "that")
                && !right.is_some_and(|r| matches!(r.lower.as_str(), "like" | "a" | "an" | "to"))
            {
                return None;
            }
            Some(Slot::Predicate(
                third,
                right.is_some_and(|r| r.original_readings().iter().any(|a| a.pos == "VB")),
            ))
        }
        _ => None,
    }
}

impl Slot {
    fn score(&self, tag: &str, past_hint: bool) -> u8 {
        let fits = match self {
            Slot::Subject(past, _) if tag.starts_with("VB:Past:") => {
                let ending = tag.rsplit(':').next().unwrap_or_default();
                if *past == "Sin" {
                    matches!(ending, "Fem" | "Masc")
                } else {
                    ending == *past
                }
            }
            Slot::Subject(_, present) => {
                (tag.starts_with("VB:Real:") || tag.starts_with("VB:Fut:"))
                    && tag.ends_with(present)
            }
            Slot::Case(case) => {
                (tag.starts_with("NN:") || tag.starts_with("ADJ:")) && tag.ends_with(case)
            }
            Slot::Modal => tag == "VB",
            Slot::Participle => tag == "VBN",
            Slot::Noun(plural) => tag == if *plural { "NNS" } else { "NN" },
            Slot::Predicate(third, base) => {
                if *base && tag == "MD" || past_hint && tag == "VBD" {
                    return 2;
                }
                tag == "VBD" || tag == if *third { "VBZ" } else { "VBP" }
            }
        };
        u8::from(fits)
    }
}

pub(super) fn order(
    lex: &Lexicon,
    ru: bool,
    prev: Option<&Token>,
    t: &Token,
    next: Option<&Token>,
    choices: &mut [String],
) {
    if choices.len() < 2
        || t.first
        || !t.space
        || t.raw != t.lower
        || !t.raw.chars().all(char::is_alphabetic)
        || choices[0].starts_with("не ")
        || choices[0].contains('ё')
    {
        return;
    }
    let Some(prev) = prev.filter(|p| !p.last) else {
        return;
    };
    let Some(slot) = (if ru {
        russian(prev)
    } else {
        english(prev, next.filter(|n| !t.last && n.space))
    }) else {
        return;
    };
    let mut best = (0, 0);
    let linking = matches!(slot, Slot::Predicate(..))
        && matches!(prev.lower.as_str(), "this" | "that" | "it")
        && next.is_some_and(|n| n.space && n.lower == "like");
    for (i, word) in choices.iter().take(8).enumerate() {
        // Never promote a name, a split, or a less local spelling change.
        if !word.chars().all(char::is_lowercase)
            || word.chars().count().abs_diff(t.raw.chars().count()) > 1
        {
            continue;
        }
        let past_hint = t.raw.ends_with('d')
            && word.ends_with("ed")
            && word.strip_suffix("ed") == t.raw.strip_suffix('d');
        let score = lex
            .analyze(word)
            .iter()
            .map(|r| {
                // Keep a compatible leading reading, but do not promote
                // a weaker dual-use noun over a possible attributive
                // adjective just because both follow an article.
                if i == 0
                    && matches!(slot, Slot::Noun(false))
                    && (r.pos == "NN:UN"
                        || r.pos.starts_with("JJ")
                            && next.is_some_and(|n| n.space && !n.first && n.has("NN")))
                {
                    1
                } else if linking
                    && r.pos == "VBZ"
                    && matches!(
                        r.lemma.as_str(),
                        "look" | "sound" | "smell" | "taste" | "feel"
                    )
                {
                    2
                } else {
                    slot.score(&r.pos, past_hint)
                }
            })
            .max()
            .unwrap_or(0);
        if score > best.0 {
            best = (score, i);
            if score == 2 || !matches!(slot, Slot::Predicate(..)) {
                break;
            }
        }
    }
    choices[..=best.1].rotate_right(1);
}
