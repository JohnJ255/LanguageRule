//! English lexical relationships that survive a change of head or number.
//! Each component has already passed spelling; use morphology, not just a
//! surface suffix, to decide which part (if any) may inflect.
use crate::{Reading, Token};

const ROLES: &[&str] = &[
    "actor",
    "artist",
    "author",
    "coach",
    "composer",
    "conductor",
    "creator",
    "critic",
    "designer",
    "developer",
    "director",
    "editor",
    "engineer",
    "filmmaker",
    "founder",
    "historian",
    "illustrator",
    "journalist",
    "lecturer",
    "lyricist",
    "manager",
    "musician",
    "operator",
    "owner",
    "painter",
    "performer",
    "philosopher",
    "photographer",
    "player",
    "poet",
    "producer",
    "publisher",
    "researcher",
    "scholar",
    "scientist",
    "screenwriter",
    "singer",
    "songwriter",
    "teacher",
    "translator",
    "writer",
];

fn profession(lemma: &str) -> bool {
    ROLES.contains(&lemma)
}

// A single referent with two roles. Only the final noun carries plural
// number. Unlike two arbitrary concrete nouns, this can stand on its own.
fn paired_noun(stem: &str, right: &[Reading]) -> bool {
    right.iter().any(|r| {
        (super::common(&r.pos) || r.pos == "NNS")
            && r.lemma != stem
            && (profession(stem) && profession(&r.lemma)
                || matches!(
                    (stem, r.lemma.as_str()),
                    ("city" | "nation", "state")
                        | ("hunter", "gatherer")
                        | ("worker", "owner")
                        | ("student", "athlete")
                ))
    })
}

// In a postpositive title the first part carries number. It is not an
// ordinary paired profession ("writer-directors", but "governors-general").
const OFFICES: &[&str] = &["governor", "secretary", "director", "consul", "lieutenant"];

pub(super) fn office(left: &[Reading]) -> bool {
    left.iter()
        .any(|r| (super::common(&r.pos) || r.pos == "NNS") && OFFICES.contains(&r.lemma.as_str()))
}

// An unrecognized side may be a near miss of a role. The other half must
// already license that role. Do not run a second dictionary search here:
// independent nouns have no following head for the normal modifier filter.
pub(super) fn repair(
    lex: &crate::Lexicon,
    speller: &crate::Speller,
    base: &str,
    tail: &str,
    left_known: bool,
) -> Option<String> {
    use super::super::entities::near;
    use crate::morphology::title;
    let (bad, anchor) = if left_known {
        (tail, base)
    } else {
        (base, tail)
    };
    if !(4..=16).contains(&bad.len()) {
        return None;
    }
    let anchor = anchor.to_ascii_lowercase();
    let lower: Vec<_> = bad.to_ascii_lowercase().chars().collect();
    let (candidates, plural): (&[&str], bool) = match (left_known, anchor.as_str()) {
        (false, "general") => (OFFICES, true),
        (true, "city" | "nation") => (&["state"], true),
        (false, "state" | "states") => (&["city", "nation"], false),
        (true, s) if office(&lex.analyze(s)) && near(&lower, "general") => (&["general"], false),
        (_, s) if profession(s) || !left_known && s.strip_suffix('s').is_some_and(profession) => {
            (ROLES, left_known)
        }
        _ => return None,
    };
    let mut result = None;
    let max_growth = if plural { 3 } else { 1 };
    for &role in candidates {
        if role.len() > bad.len() + 1 || role.len() + max_growth < bad.len() {
            continue;
        }
        let extra = match role {
            "secretary" => "secretaries".to_owned(),
            "coach" => "coaches".to_owned(),
            _ => format!("{role}s"),
        };
        for form in [role, extra.as_str()]
            .into_iter()
            .take(1 + usize::from(plural))
        {
            if form.len().abs_diff(bad.len()) > 1 || !near(&lower, form) || !speller.accepts(form) {
                continue;
            }
            let (first, last) = if left_known {
                (anchor.as_str(), form)
            } else {
                (form, anchor.as_str())
            };
            if tail.starts_with(char::is_uppercase) && last != "general" {
                continue;
            }
            let left = lex.analyze(first);
            if !(last == "general" && office(&left)
                || last != "general"
                    && left.iter().any(|r| super::common(&r.pos))
                    && paired_noun(first, &lex.analyze(last)))
            {
                continue;
            }
            let fixed = if bad.starts_with(char::is_uppercase) {
                title(form)
            } else {
                form.to_owned()
            };
            let word = if left_known {
                format!("{base}-{fixed}")
            } else {
                format!("{fixed}-{tail}")
            };
            if !speller.forbidden(&word) && result.replace(word).is_some() {
                return None;
            }
        }
    }
    result
}

fn hue(s: &str) -> bool {
    matches!(
        s,
        "black"
            | "blue"
            | "brown"
            | "green"
            | "orange"
            | "pink"
            | "purple"
            | "red"
            | "violet"
            | "white"
            | "yellow"
            | "gray"
            | "gold"
            | "silver"
            | "amber"
            | "beige"
            | "cream"
            | "crimson"
            | "lavender"
            | "lilac"
            | "maroon"
            | "scarlet"
            | "turquoise"
    )
}

// Only the first hue can be weakened. Require a real adjective reading
// as well as a colour stem: a suffix alone would also admit "foolish".
pub(super) fn shade(s: &str) -> bool {
    hue(s)
        || s.strip_suffix("ish")
            .is_some_and(|base| hue(base) || matches!(base, "redd" | "blu" | "whit" | "purpl"))
}

// A clock reading and a musical time signature both contain two numbers.
// They use different ranges and need a phrase that establishes their role.
fn numbers(stem: &str, tail: &str, prev: &str, next: Option<&Token>) -> bool {
    let face = matches!(
        stem,
        "one"
            | "two"
            | "three"
            | "four"
            | "five"
            | "six"
            | "seven"
            | "eight"
            | "nine"
            | "ten"
            | "eleven"
            | "twelve"
    );
    if matches!(tail, "two" | "four" | "eight" | "sixteen")
        && next.is_some_and(|n| matches!(n.lower.as_str(), "time" | "meter" | "rhythm" | "beat"))
    {
        return face || matches!(stem, "thirteen" | "fifteen" | "sixteen");
    }
    // A time preposition alone doesn't license a count: contrast
    // "for seven-thirty" with "for seven-thirty guests".
    face && !next.is_some_and(|n| n.has("NNS"))
        && matches!(
            tail,
            "ten"
                | "eleven"
                | "twelve"
                | "thirteen"
                | "fourteen"
                | "fifteen"
                | "sixteen"
                | "seventeen"
                | "eighteen"
                | "nineteen"
                | "twenty"
                | "thirty"
                | "forty"
                | "fifty"
        )
        && (matches!(
            prev,
            "at" | "around"
                | "for"
                | "till"
                | "before"
                | "after"
                | "until"
                | "since"
                | "from"
                | "to"
                | "by"
                | "about"
                | "past"
                | "is"
                | "was"
        ) || next.is_some_and(|n| {
            matches!(
                n.lower.as_str(),
                "am" | "pm" | "tonight" | "tomorrow" | "train" | "flight" | "bus" | "meeting"
            )
        }))
}

// Used by the spelling checks and the one-component repair filter, so
// an inflected alternative cannot bypass the model that licenses it.
pub(in crate::checker) fn licensed(
    lex: &crate::Lexicon,
    stem: &str,
    tail: &str,
    left: &[Reading],
    right: &[Reading],
    previous: Option<&Token>,
    next: Option<&Token>,
) -> bool {
    let noun = left.iter().any(|r| super::common(&r.pos));
    let singular = right.iter().any(|r| super::common(&r.pos));
    let cardinal = left.iter().any(|r| r.pos == "CD");
    if super::prefix_conflict(lex, stem, right) {
        return false;
    }
    let head = next.is_some_and(|n| n.has("NN") && !n.has("NNP"));
    let prev = previous.map(|p| p.lower.as_str()).unwrap_or("");
    let attribute = head
        || matches!(
            prev,
            "is" | "are"
                | "was"
                | "were"
                | "be"
                | "been"
                | "seem"
                | "seems"
                | "seemed"
                | "look"
                | "looks"
                | "looked"
                | "how"
                | "so"
                | "very"
                | "rather"
                | "quite"
                | "too"
        );
    if noun && paired_noun(stem, right) {
        return true;
    }
    // A determiner plus an unknown word can still anchor a participial
    // adjective. Check the unknown token independently; never consume it
    // or let this weaker signal license bare pairs such as "three-year".
    let possible_head = previous.is_some_and(|p| p.has("DT") || p.has("PRP$"))
        && next.is_some_and(|n| {
            n.original_readings().is_empty()
                && n.raw.len() >= 3
                && n.raw.chars().all(char::is_alphabetic)
        });
    if super::roles::property(
        lex,
        stem,
        tail,
        left,
        right,
        attribute || possible_head,
        head || possible_head,
    ) {
        return true;
    }
    if super::roles::licensed(stem, tail, left, right, previous, head, attribute) {
        return true;
    }
    if super::productivity::licensed(lex, stem, tail, left, right, previous, next) {
        return true;
    }
    if super::constructions::licensed(lex, stem, tail, left, right, previous, next) {
        return true;
    }
    if super::phrases::licensed(lex, stem, tail, left, right, previous, next) {
        return true;
    }

    if cardinal {
        // Multiples of a fractional unit take plural agreement. An
        // arbitrary plural measurement cannot serve as a denominator.
        if next.is_some_and(|n| n.lower == "of")
            && !matches!(
                stem,
                "zero" | "hundred" | "thousand" | "million" | "billion"
            )
            && right.iter().any(|r| {
                (if stem == "one" {
                    super::common(&r.pos)
                } else {
                    r.pos == "NNS"
                }) && matches!(
                    r.lemma.as_str(),
                    "half"
                        | "quarter"
                        | "third"
                        | "fourth"
                        | "fifth"
                        | "sixth"
                        | "seventh"
                        | "eighth"
                        | "ninth"
                        | "tenth"
                        | "twelfth"
                        | "sixteenth"
                        | "hundredth"
                        | "thousandth"
                )
            })
        {
            return true;
        }
        if right.iter().any(|r| r.pos == "CD") && numbers(stem, tail, prev, next) {
            return true;
        }
        // Counted members of a group, not arbitrary noun pairings. A
        // standalone package may be plural; a modifier stays singular.
        if right
            .iter()
            .any(|r| r.lemma == "pack" && (super::common(&r.pos) || r.pos == "NNS"))
        {
            return if head {
                singular
            } else {
                next.is_some_and(|n| n.lower == "of")
                    || previous.is_some_and(|p| {
                        p.has("DT") || p.has("CD") || p.has("PRP$") || p.lower == "or"
                    })
            };
        }
        if head
            && singular
            && matches!(
                tail,
                "continent"
                    | "country"
                    | "nation"
                    | "province"
                    | "state"
                    | "county"
                    | "city"
                    | "town"
                    | "island"
                    | "district"
                    | "school"
                    | "campus"
                    | "team"
                    | "club"
                    | "player"
                    | "person"
                    | "member"
                    | "family"
                    | "parent"
                    | "adult"
                    | "child"
                    | "dollar"
                    | "cent"
                    | "euro"
                    | "yen"
                    | "franc"
                    | "peso"
                    | "language"
                    | "subject"
                    | "course"
                    | "episode"
                    | "volume"
                    | "count"
                    | "strike"
                    | "star"
                    | "point"
                    | "grade"
                    | "rank"
            )
        {
            return true;
        }
        // A bowling strike knocks down all ten pins. Other counts
        // still need a head noun ("three-strike rule").
        if stem == "ten"
            && tail == "strike"
            && singular
            && previous.is_some_and(|p| p.has("DT") || p.has("PRP$"))
        {
            return true;
        }
    }

    if left.iter().any(|r| r.pos == "JJ")
        && right.iter().any(|r| r.pos == "JJ")
        && (matches!(
            (stem, tail),
            ("east", "west") | ("west", "east") | ("north", "south") | ("south", "north")
        ) || attribute && stem != tail && shade(stem) && hue(tail)
            || attribute
                && tail == "sized"
                && matches!(stem, "full" | "medium" | "small" | "large"))
    {
        return true;
    }
    if attribute
        && noun
        && right.iter().any(|r| r.pos == "JJ")
        && matches!(
            (stem, tail),
            ("test" | "grade" | "mask" | "clothing", "optional")
                | (
                    "test"
                        | "grade"
                        | "color"
                        | "race"
                        | "gender"
                        | "age"
                        | "need"
                        | "name"
                        | "context",
                    "blind"
                )
        )
    {
        return true;
    }
    if head && noun && tail == "type" && singular {
        return true;
    }

    // A capitalized model name can follow a phrasal participle. Demand
    // both a particle reading and the appropriate verb sense.
    if (attribute || next.is_some_and(|n| n.has("NNP") || n.raw.starts_with(char::is_uppercase)))
        && tail == "out"
        && right.iter().any(|r| r.pos == "RP")
        && left.iter().any(|r| {
            r.pos == "VBN"
                && matches!(
                    r.lemma.as_str(),
                    "trick" | "pimp" | "deck" | "wear" | "burn" | "sell"
                )
        })
    {
        return true;
    }

    if previous.is_some_and(|p| p.has("DT") || p.has("PRP$") || p.has("CD")) || head {
        if matches!(stem, "drive" | "walk")
            && matches!(tail, "thru" | "through")
            && left.iter().any(|r| r.pos == "VB")
        {
            return true;
        }
        if left.iter().any(|r| r.pos == "VBG")
            && right.iter().any(|r| r.pos == "RP")
            && matches!(
                (stem, tail),
                ("falling" | "coming", "out") | ("handing", "over")
            )
        {
            return true;
        }
    }
    stem == "self"
        && right.iter().any(|r| {
            r.pos.starts_with("VB")
                && matches!(
                    r.lemma.as_str(),
                    "censor"
                        | "identify"
                        | "publish"
                        | "diagnose"
                        | "govern"
                        | "medicate"
                        | "isolate"
                        | "regulate"
                        | "destruct"
                )
        })
}
