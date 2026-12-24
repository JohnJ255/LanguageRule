//! Productive English compounds. Require evidence for the construction
//! independently of edit-distance neighbours of the entire string.
use super::orthography::titled;
use crate::{Lexicon, Speller, Token};

mod classes;
mod constructions;
mod frame;
mod phrases;
mod productivity;
mod roles;
pub(super) use classes::licensed;
pub(super) use constructions::prefix_conflict;
pub(super) use frame::following;

pub(super) enum Decision {
    Accept,
    Correct(String),
    Unknown,
}

fn common(tag: &str) -> bool {
    matches!(tag, "NN" | "NN:U" | "NN:UN")
}

// Some open noun phrases have a hyphenated attributive entry in the
// dictionary. Require both its adjective-only analysis and a determiner
// or possessive immediately before a terminal noun. Do not suppress a
// noun homograph, a mentioned spelling or a modifier before another word.
pub(super) fn terminal_noun(
    lex: &Lexicon,
    speller: &Speller,
    word: &str,
    previous: Option<&Token>,
) -> Option<String> {
    let (stem, tail) = word.split_once('-')?;
    if !previous.is_some_and(|p| p.has("DT") || p.has("PRP$"))
        || !stem.bytes().all(|c| c.is_ascii_lowercase())
        || !tail.bytes().all(|c| c.is_ascii_lowercase())
        || !speller.accepts(word)
        || !speller.accepts(stem)
        || !speller.accepts(tail)
    {
        return None;
    }
    let tagged = lex.analyze(word);
    (!tagged.is_empty()
        && tagged.iter().all(|r| r.pos == "JJ")
        && phrases::open_noun(stem, &lex.analyze(tail), previous, None))
    .then(|| format!("{stem} {tail}"))
}

pub(super) fn classify(
    lex: &Lexicon,
    speller: &Speller,
    word: &str,
    previous: Option<&Token>,
    next: Option<&Token>,
) -> Decision {
    use Decision::*;
    let Some((base, tail)) = word.split_once('-') else {
        return Unknown;
    };
    // The result of rejoining a modifier must itself be accepted in the
    // same position. Do not extend this to arbitrary chains of words.
    if let Some(head) = next.filter(|n| n.has("NN") && !n.has("NNP")) {
        if let Some((first, last)) = word.split_once("-the-") {
            if !speller.forbidden(word) && separated(first, &format!("the-{last}"), head).is_some()
            {
                return Accept;
            }
        }
        if matches!(
            tail,
            "year-old" | "month-old" | "week-old" | "day-old" | "hour-old"
        ) && !speller.forbidden(word)
            && (base.bytes().all(|b| b.is_ascii_digit())
                || speller.accepts(base)
                    && lex
                        .analyze(&base.to_ascii_lowercase())
                        .iter()
                        .any(|r| r.pos == "CD"))
        {
            return Accept;
        }
    }
    if (base.len() < 3 && !matches!(base, "re" | "co" | "ex" | "Re" | "Co" | "Ex"))
        || (tail.len() < 3 && !matches!(tail, "up" | "in" | "on"))
        || !(base.bytes().all(|b| b.is_ascii_lowercase()) || titled(base, false))
        || !(tail.bytes().all(|b| b.is_ascii_lowercase())
            || titled(base, false) && titled(tail, false))
        || speller.forbidden(word)
        || speller.forbidden(base)
    {
        return Unknown;
    }
    let left_known = speller.accepts(base);
    let right_known = speller.accepts(tail);
    if base.eq_ignore_ascii_case(tail) {
        // Interjections are reduplicated, unlike arbitrary noun pairs.
        return if left_known && right_known && lex.analyze(tail).iter().any(|r| r.pos == "UH") {
            Accept
        } else {
            Unknown
        };
    }
    if !left_known && right_known && roles::bound_scale(lex, base, tail) {
        return Accept;
    }
    // An inflected particle can be prohibited as a stand-alone word.
    // This is a plural of a known *whole* spelling (trade-in -> trade-ins),
    // not an exception for that particle or for arbitrary V + particle.
    if left_known && !right_known && tail.bytes().all(|b| b.is_ascii_lowercase()) {
        if let Some(particle) = tail.strip_suffix('s') {
            if matches!(
                particle,
                "in" | "on" | "up" | "off" | "out" | "over" | "down"
            ) && speller.accepts(particle)
                && speller.accepts(&format!("{base}-{particle}"))
                && lex
                    .analyze(tail)
                    .iter()
                    .any(|r| r.pos == "NNS" && r.lemma == particle)
                && lex.analyze(particle).iter().any(|r| r.pos == "RP")
                && lex
                    .analyze(&base.to_ascii_lowercase())
                    .iter()
                    .any(|r| r.pos == "VB")
            {
                return Accept;
            }
        }
    }
    if speller.forbidden(tail) {
        return Unknown;
    }
    if !left_known && right_known && phrases::combining(lex, base, tail) {
        return Accept;
    }
    if left_known && !right_known && constructions::bound_adjective(lex, speller, base, tail) {
        return Accept;
    }
    if left_known != right_known {
        if let Some(word) = classes::repair(lex, speller, base, tail, left_known) {
            return Correct(word);
        }
        if let Some(word) = roles::repair(lex, speller, base, tail, left_known, previous, next) {
            return Correct(word);
        }
    }
    if !left_known {
        return Unknown;
    }
    let key = base.to_ascii_lowercase();
    let stem = key.as_str();
    let left = lex.analyze(stem);
    if right_known && tail.eq_ignore_ascii_case("general") && classes::office(&left) {
        return Accept;
    }
    if tail.starts_with(char::is_uppercase) {
        return Unknown;
    }
    let noun = left.iter().any(|r| common(&r.pos));
    let head = next.is_some_and(|n| n.has("NN") && !n.has("NNP"));
    if !right_known {
        // A dictionary rejection in the selected locale takes priority
        // over productive syntax. Offer a US form only if independently
        // attested and the following noun supports an attributive reading.
        if head && noun {
            if let Some(root) = tail.strip_suffix("our") {
                let american = format!("{root}or");
                let fixed = format!("{base}-{american}");
                if speller.accepts(&american)
                    && lex.analyze(&american).iter().any(|r| common(&r.pos))
                    && !speller.forbidden(&fixed)
                    && matches!(american.as_str(), "flavor" | "color" | "odor")
                {
                    return Correct(fixed);
                }
            }
        }
        return Unknown;
    }
    let right = lex.analyze(tail);
    let singular = right.iter().any(|r| common(&r.pos));
    let adj = right.iter().any(|r| r.pos == "JJ");
    let past = right.iter().any(|r| r.pos == "VBN");
    let cardinal = left.iter().any(|r| r.pos == "CD");
    // In "my week off", off is a separate particle, not a second
    // noun. A whole-word edit such as "lay-off" changes the meaning.
    if tail == "off"
        && right.iter().any(|r| r.pos == "RP")
        && left.iter().any(|r| {
            (common(&r.pos) || r.pos == "NNS")
                && matches!(r.lemma.as_str(), "hour" | "day" | "week" | "month" | "year")
        })
        && previous.is_some_and(|p| {
            p.has("DT")
                || p.has("PRP$")
                || p.has("CD")
                || p.readings.iter().any(|r| {
                    r.pos.starts_with("VB")
                        && matches!(r.lemma.as_str(), "take" | "get" | "have" | "request")
                })
        })
        // "But" and "if" also have noun readings; they do not provide
        // a nominal head after the time phrase. Likewise for start/end
        // predicates and temporal adjuncts.
        && (!head || next.is_some_and(|n| {
            n.original_readings().iter().any(|r| r.pos == "CC")
                || matches!(n.lower.as_str(), "last" | "next" | "tomorrow" | "yesterday" | "today")
                || n.original_readings().iter().any(|r| {
                    matches!(r.pos.as_str(), "VBZ" | "VBP" | "VBD")
                        && matches!(r.lemma.as_str(), "start" | "end" | "begin" | "finish" | "fall")
                })
        }))
    {
        return Correct(format!("{base} {tail}"));
    }
    if licensed(lex, stem, tail, &left, &right, previous, next) {
        return Accept;
    }
    // A plural in an attributive measure is an inflection error,
    // not necessarily an edit-distance neighbour of the singular.
    // Recheck the whole modifier in its *original* syntactic slot.
    if (cardinal || roles::ordinal(stem))
        && head
        && !singular
        && !next.is_some_and(|n| n.has("IN") || n.has("CC"))
    {
        let mut result = None;
        for form in right.iter().filter(|r| r.pos == "NNS" && r.lemma != tail) {
            let candidate = format!("{base}-{}", form.lemma);
            if !speller.forbidden(&candidate)
                && speller.accepts(&form.lemma)
                && licensed(
                    lex,
                    stem,
                    &form.lemma,
                    &left,
                    &lex.analyze(&form.lemma),
                    previous,
                    next,
                )
            {
                if result.as_ref().is_some_and(|s| s != &candidate) {
                    return Unknown;
                }
                result = Some(candidate);
            }
        }
        if let Some(value) = result {
            return Correct(value);
        }
    }
    if phrases::open_noun(stem, &right, previous, next) {
        return Correct(format!("{base} {tail}"));
    }
    // "early" has both adjective and adverb readings. Only allow its
    // adjectival use in the bounded seasonal pattern below.
    if stem.ends_with("ly")
        && left.iter().any(|r| r.pos == "RB")
        && !(stem == "early" && period(tail))
    {
        if (head || next.is_some_and(|n| n.has("VBN") || n.has("JJ")))
            && (past || adj || right.iter().any(|r| r.pos == "VBG"))
            && !left.iter().any(|r| r.pos.starts_with("JJ"))
        {
            return Correct(format!("{base} {tail}"));
        }
        return Unknown;
    }

    // A count precedes a plural noun; a numbered unit inside an
    // attributive compound is singular. Do not license "five-days".
    if cardinal
        && matches!(tail, "hundred" | "thousand" | "million" | "billion")
        && right.iter().any(|r| r.pos == "CD")
        && next.is_some_and(|n| n.has("NNS") && !n.has("NNP"))
    {
        return Correct(format!("{base} {tail}"));
    }
    // Productive reflexive nouns and adjectives. Exclude arbitrary
    // concrete nouns: "self-chair" is not evidence of an action.
    if stem == "self"
        && (past && adj
            || singular
                && (["tion", "sion", "ment", "ance", "ence", "ness"]
                    .iter()
                    .any(|suffix| tail.ends_with(suffix))
                    || matches!(
                        tail,
                        "care"
                            | "belief"
                            | "censorship"
                            | "discovery"
                            | "image"
                            | "restraint"
                            | "sacrifice"
                            | "harm"
                            | "help"
                            | "respect"
                            | "esteem"
                            | "trust"
                            | "control"
                            | "defense"
                            | "doubt"
                            | "discipline"
                            | "interest"
                            | "worth"
                            | "service"
                            | "love"
                            | "study"
                            | "rule"
                    )))
    {
        return Accept;
    }
    if stem == "mid"
        && right.iter().any(|r| r.pos == "NNS")
        && matches!(
            tail,
            "twenties"
                | "thirties"
                | "forties"
                | "fifties"
                | "sixties"
                | "seventies"
                | "eighties"
                | "nineties"
        )
    {
        return Accept;
    }

    let prev = previous.map(|p| p.lower.as_str()).unwrap_or("");
    let linked = matches!(
        prev,
        "is" | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "seem"
            | "seems"
            | "seemed"
            | "feel"
            | "feels"
            | "felt"
            | "look"
            | "looks"
            | "looked"
    );
    let determiner = previous.is_some_and(|p| p.has("DT") || p.has("PRP$") || p.has("CD"));
    if (head || linked || next.is_some_and(|n| n.lower == "than"))
        && (noun && tail == "like" && adj
            || stem == "well" && past && adj
            || tail == "looking" && adj && left.iter().any(|r| r.pos.starts_with("JJ"))
            || tail == "length"
                && noun
                && matches!(
                    stem,
                    "ankle" | "floor" | "knee" | "shoulder" | "waist" | "wrist"
                ))
        || tail == "spirited"
            && adj
            && left.iter().any(|r| r.pos == "JJ")
            && (linked
                || head
                || next.is_some_and(|n| n.lower == "than")
                || matches!(prev, "how" | "so" | "rather" | "very" | "too" | "quite"))
    {
        return Accept;
    }
    if determiner
        && (stem == "must"
            && right.iter().any(|r| r.pos == "VB")
            && matches!(
                tail,
                "read" | "try" | "see" | "visit" | "have" | "buy" | "watch"
            )
            || tail == "length" && noun && next.is_some_and(|n| n.lower == "of")
            || tail == "shaped"
                && past
                && noun
                && next.is_some_and(|n| {
                    n.raw.chars().all(char::is_alphabetic) && n.original_readings().is_empty()
                }))
    {
        return Accept;
    }
    if noun
        && (head || matches!(prev, "with" | "of" | "for" | "in"))
        && matches!(
            tail,
            "rearing" | "raising" | "keeping" | "making" | "building"
        )
        && right.iter().any(|r| r.pos == "VBG")
    {
        return Accept;
    }
    if !head {
        return Unknown;
    }
    if noun
        && adj
        && matches!(
            tail,
            "dependent"
                | "rich"
                | "poor"
                | "heavy"
                | "light"
                | "intensive"
                | "related"
                | "sensitive"
                | "flavored"
        )
        || noun
            && matches!(tail, "facing" | "seeking" | "loving" | "bearing")
            && right.iter().any(|r| r.pos == "VBG")
        || noun && matches!(tail, "length" | "color" | "flavor" | "odor") && singular
        || tail == "out" && left.iter().any(|r| r.pos == "VBN")
        || cardinal
            && singular
            && matches!(
                tail,
                "room"
                    | "floor"
                    | "story"
                    | "bedroom"
                    | "door"
                    | "wheel"
                    | "lane"
                    | "row"
                    | "screen"
                    | "window"
            )
    {
        return Accept;
    }
    if singular
        && left.iter().any(|r| r.pos == "JJ")
        && (matches!(stem, "early" | "late" | "mid") && period(tail)
            || matches!(
                (stem, tail),
                (
                    "low" | "high" | "middle" | "upper",
                    "income" | "class" | "price" | "level"
                ) | ("full" | "whole" | "upper" | "lower", "body")
                    | ("whole", "grain" | "wheat" | "milk" | "food")
                    | ("front" | "back", "row" | "seat" | "page" | "door")
            ))
    {
        return Accept;
    }
    Unknown
}

fn period(tail: &str) -> bool {
    matches!(
        tail,
        "spring"
            | "summer"
            | "fall"
            | "autumn"
            | "winter"
            | "morning"
            | "afternoon"
            | "evening"
            | "night"
    )
}

// In split four-part modifiers both pieces are usually flagged and
// neither suggestion can recover the intended word. Rejoin only when
// the outer stems, both function words and a following head agree.
pub(super) fn separated(first: &str, last: &str, head: &Token) -> Option<String> {
    let left = first.strip_suffix("-of")?;
    let right = last.strip_prefix("the-")?;
    if !head.has("NN")
        || head.has("NNP")
        || !matches!(
            (left, right),
            ("state", "art")
                | ("top", "line")
                | ("end", "year" | "day" | "line")
                | ("middle", "road" | "night")
                | ("out", "box" | "way")
                | ("back", "envelope")
        )
    {
        return None;
    }
    Some(format!("{first}-{last}"))
}

// In a price or a rate reaching a multi-year high/low, the final
// word IS the noun. Preserve the hyphen advice before a real head.
pub(super) fn extreme(lex: &Lexicon, marked: &str, following: &str) -> bool {
    let Some((unit, "high" | "low")) = marked.split_once(' ') else {
        return false;
    };
    let Some((number, "year" | "month" | "week" | "day")) = unit.split_once('-') else {
        return false;
    };
    (number.bytes().all(|b| b.is_ascii_digit())
        || lex.analyze(number).iter().any(|r| r.pos == "CD"))
        && (following.is_empty()
            || following.starts_with(['.', ',', ';', ':', '!', '?', '\n'])
            || matches!(
                following.split_whitespace().next(),
                Some(
                    "after"
                        | "before"
                        | "for"
                        | "in"
                        | "on"
                        | "as"
                        | "following"
                        | "when"
                        | "during"
                        | "since"
                        | "and"
                        | "of"
                )
            ))
}
