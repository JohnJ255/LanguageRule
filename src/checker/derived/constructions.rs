//! Relations involving a complete phrase. A count inside a modifier
//! and a plural on a standalone noun have different requirements. Apply
//! the same evidence to proposed repairs as to words in the input.
use super::{classes::shade, common, roles::ordinal};
use crate::{Lexicon, Reading, Speller, Token};

fn tagged(rs: &[Reading], tag: &str) -> bool {
    rs.iter().any(|r| r.pos == tag)
}

fn singular(rs: &[Reading]) -> bool {
    rs.iter().any(|r| common(&r.pos))
}

// "Sub" is both a prefix and a shortening of "submarine". A bare
// participle cannot rely on the NN reading alone. Keep adjectival and
// nominal senses, independently attested closed verbs / nominal bases,
// and actions that really can be performed from a vessel.
pub(in crate::checker) fn prefix_conflict(lex: &Lexicon, stem: &str, right: &[Reading]) -> bool {
    if stem != "sub" || tagged(right, "JJ") || singular(right) {
        return false;
    }
    let mut verbs = right
        .iter()
        .filter(|r| matches!(r.pos.as_str(), "VBN" | "VBG"))
        .peekable();
    verbs.peek().is_some()
        && !verbs.any(|r| {
            matches!(
                r.lemma.as_str(),
                "launch" | "carry" | "deploy" | "mount" | "base" | "fire"
            ) || !lex.analyze(&format!("sub{}", r.lemma)).is_empty()
        })
}

fn time_unit(s: &str) -> bool {
    matches!(
        s,
        "second"
            | "minute"
            | "hour"
            | "day"
            | "week"
            | "month"
            | "year"
            | "decade"
            | "century"
            | "millennium"
    )
}

// The dictionary need not contain a possessive adjective in isolation.
// Require both a nominal base and two *different* tagged compounds with
// the same derivation, not merely an arbitrary word suffixed with -ed.
pub(super) fn bound_adjective(lex: &Lexicon, speller: &Speller, base: &str, tail: &str) -> bool {
    let Some(root) = tail.strip_suffix("ed") else {
        return false;
    };
    if root.len() < 3 || !tail.bytes().all(|c| c.is_ascii_lowercase()) {
        return false;
    }
    let base = base.to_ascii_lowercase();
    let left = lex.analyze(&base);
    if !tagged(&left, "JJ") || tagged(&left, "CD") || base.ends_with("ly") {
        return false;
    }
    let noun = |s: &str| speller.accepts(s) && singular(&lex.analyze(s));
    if !(noun(root) || noun(&format!("{root}e"))) {
        return false;
    }
    [
        "good", "ill", "bad", "kind", "hard", "soft", "strong", "weak", "long", "short",
    ]
    .into_iter()
    .filter(|&a| {
        let form = format!("{a}-{tail}");
        a != base && speller.accepts(&form) && tagged(&lex.analyze(&form), "JJ")
    })
    .take(2)
    .count()
        == 2
}

// Ablaut reduplication: the onset and coda stay fixed; the stressed
// vowel changes in a fixed direction. Plural number is on the last part.
fn ablaut(first: &str, second: &str) -> bool {
    if !(3..=6).contains(&first.len()) || first.len() != second.len() {
        return false;
    }
    let Some(i) = first.find('i') else {
        return false;
    };
    i > 0
        && i + 1 < first.len()
        && matches!(second.as_bytes()[i], b'a' | b'o')
        && first.as_bytes()[..i] == second.as_bytes()[..i]
        && first.as_bytes()[i + 1..] == second.as_bytes()[i + 1..]
}

// Names of processes can either take an object or be coordinated
// (buying-selling, supply-demand). Do not infer a technical relation
// from two concrete nouns just because a third noun follows.
pub(super) fn abstract_head(tail: &str) -> bool {
    [
        "tion", "sion", "ment", "ence", "ance", "ency", "ancy", "ship", "ity", "ism", "ics", "ium",
    ]
    .iter()
    .any(|e| tail.len() >= e.len() + 2 && tail.ends_with(e))
}

fn phrase(stem: &str, tail: &str) -> bool {
    match tail {
        "life" | "world" | "time" | "story" | "event" => matches!(
            stem,
            "real" | "actual" | "true" | "full" | "part" | "everyday" | "daily" | "live"
        ),
        "zone" | "area" | "region" | "space" | "site" | "sector" | "field" => true,
        "carpet" | "collar" | "label" | "light" | "tape" | "flag" | "card" | "letter" | "line" => {
            shade(stem)
        }
        "drink" | "food" | "water" | "goods" | "power" | "rock" | "science" | "currency" => {
            matches!(stem, "soft" | "hard" | "fast" | "slow" | "fresh" | "clean")
        }
        "top" | "side" | "front" | "end" | "level" | "bottom" | "corner" => matches!(
            stem,
            "left" | "right" | "far" | "near" | "lower" | "upper" | "middle" | "top" | "bottom"
        ),
        _ => false,
    }
}

pub(super) fn licensed(
    lex: &Lexicon,
    stem: &str,
    tail: &str,
    left: &[Reading],
    right: &[Reading],
    previous: Option<&Token>,
    next: Option<&Token>,
) -> bool {
    if stem.len() < 3 || tail.len() < 3 || stem.ends_with("ly") && tagged(left, "RB") {
        return false;
    }
    let head = next.is_some_and(|n| n.has("NN") && !n.has("NNP"));
    let prev = previous.map_or("", |t| t.lower.as_str());
    let predicate = matches!(
        prev,
        "is" | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "being"
            | "look"
            | "looked"
            | "looks"
            | "feel"
            | "felt"
            | "feels"
            | "seem"
            | "seems"
            | "seemed"
            | "appear"
            | "appears"
            | "appeared"
            | "remain"
            | "remained"
            | "become"
            | "became"
            | "very"
            | "quite"
    );
    let property = head || predicate;
    let adj = tagged(left, "JJ");
    let noun = singular(left);
    let nominal = singular(right);
    let adjective = tagged(right, "JJ");
    let counted = tagged(left, "CD");
    // A counted unit needs a singular *and* a plural paradigm.
    // A bare NN reading can be an abbreviation (e.g. "acct" for
    // "account") and can mask a typo in another word. Read the plural
    // from the analyzer or synthesizer, never infer it from a suffix.
    // A rank and a quantity both select an uninflected countable
    // component before a separate head. A rank does not, however,
    // quantify a comparator ("fourth-faster") or a fractional amount.
    if counted
        || adj && (ordinal(stem) && head || matches!(stem, "single" | "double" | "triple" | "twin"))
    {
        if head
            && !tagged(right, "CD")
            && !tagged(right, "NNS")
            && !(ordinal(stem) && (tagged(right, "JJR") || tagged(right, "RBR")))
            && right
                .iter()
                .any(|r| matches!(r.pos.as_str(), "NN" | "NN:UN"))
            && (lex
                .analyze(&format!("{tail}s"))
                .iter()
                .any(|r| r.pos == "NNS" && r.lemma == tail)
                || !lex.generate(tail, |p| p == "NNS").is_empty())
        {
            return true;
        }
        // An adverb can derive from an attested compound adjective;
        // a count by itself is not a licence to hyphenate an adverb.
        return counted
            && (tail == "nil" && nominal && (head || matches!(prev, "won" | "lost" | "led"))
                || tagged(right, "RB")
                    && tail.strip_suffix("ly").is_some_and(|base| {
                        tagged(&lex.analyze(&format!("{stem}-{base}")), "JJ")
                    }));
    }
    if adj
        && ordinal(stem)
        && right
            .iter()
            .any(|r| (common(&r.pos) || r.pos == "NNS") && r.lemma == "grader")
    {
        return true;
    }
    if matches!(stem, "mid" | "late" | "early")
        && adjective
        && ordinal(tail)
        && next.is_some_and(|n| {
            matches!(
                n.lower.as_str(),
                "century" | "centuries" | "dynasty" | "decade"
            )
        })
    {
        return true;
    }
    if stem == "half"
        && right.iter().any(|r| {
            let kin = matches!(
                r.lemma.as_str(),
                "sibling" | "sister" | "brother" | "uncle" | "aunt" | "cousin"
            );
            kin && (common(&r.pos) || r.pos == "NNS")
                || common(&r.pos)
                    && (time_unit(tail)
                        || matches!(
                            tail,
                            "mile"
                                | "kilometer"
                                | "liter"
                                | "pound"
                                | "inch"
                                | "price"
                                | "size"
                                | "life"
                                | "truth"
                                | "step"
                        ))
        })
    {
        return true;
    }
    if head
        && (noun
            && time_unit(stem)
            && (tail == "ago" && tagged(right, "RB") || tail == "old" && adjective)
            || adj
                && matches!(
                    stem,
                    "first"
                        | "last"
                        | "this"
                        | "same"
                        | "next"
                        | "final"
                        | "whole"
                        | "full"
                        | "past"
                )
                && time_unit(tail)
                && nominal)
    {
        return true;
    }
    if noun
        && right
            .iter()
            .any(|r| (common(&r.pos) || r.pos == "NNS") && ablaut(stem, &r.lemma))
    {
        return true;
    }
    if stem == "sub" && nominal && !tagged(right, "CD")
        || stem == "self"
            && nominal
            && matches!(
                tail,
                "concept"
                    | "perception"
                    | "esteem"
                    | "awareness"
                    | "portrait"
                    | "inquiry"
                    | "doubt"
                    | "knowledge"
            )
    {
        return true;
    }
    // A participle followed by a particle can head a nominal group,
    // including after an intervening adjective ("a severe ...").
    if tagged(left, "VBG")
        && tagged(right, "RP")
        && previous.is_some_and(|p| p.has("DT") || p.has("JJ") || p.has("PRP$"))
        && matches!(
            tail,
            "off" | "out" | "over" | "in" | "down" | "away" | "back"
        )
    {
        return true;
    }
    if head
        && (adjective && matches!(stem, "once" | "still" | "then" | "ever") && tagged(left, "RB")
            || tagged(left, "JJS") && tail == "ever" && tagged(right, "RB")
            || (adj || noun) && nominal && abstract_head(tail)
            || adj && nominal && phrase(stem, tail)
            || adj && tagged(right, "VBG") && nominal
            || noun && matches!(tail, "top" | "side" | "front" | "edge") && nominal)
    {
        return true;
    }
    // A role used as a title can stand alone; it is not a modifier
    // licensing any name that happens to follow. The title inflects.
    if noun
        && previous.is_some_and(|p| p.has("DT") || p.has("PRP$") || p.has("CD"))
        && right.iter().any(|r| {
            (common(&r.pos) || r.pos == "NNS")
                && (matches!(
                    r.lemma.as_str(),
                    "king"
                        | "queen"
                        | "prince"
                        | "princess"
                        | "lord"
                        | "god"
                        | "goddess"
                        | "master"
                        | "hero"
                        | "leader"
                ) || stem == "wannabe" && !tagged(right, "CD"))
        })
    {
        return true;
    }
    // A conventional purpose modifier can precede another member
    // of the same noun phrase ("dining-room table").
    if tagged(left, "VBG")
        && nominal
        && matches!(
            tail,
            "room" | "hall" | "area" | "space" | "table" | "desk" | "chair" | "machine" | "board"
        )
    {
        return true;
    }
    if stem == "flat"
        && tail == "out"
        && tagged(right, "RP")
        && next.is_some_and(|t| t.has("JJ") || t.has("RB"))
    {
        return true;
    }
    if stem == "out"
        && tagged(right, "VB")
        && matches!(prev, "and" | "or" | "then")
        && next.is_some_and(|t| t.has("DT") || t.has("PRP_O"))
    {
        return true;
    }
    if adj
        && right.iter().any(|r| r.pos == "VBN" && r.lemma == "theme")
        && (property || next.is_some_and(|n| n.raw.starts_with(char::is_uppercase)))
    {
        return true;
    }
    if !property {
        return false;
    }
    if adjective
        && (noun
            && matches!(
                tail,
                "safe"
                    | "compatible"
                    | "compliant"
                    | "eligible"
                    | "worthy"
                    | "thin"
                    | "thick"
                    | "strong"
                    | "tight"
                    | "sharp"
                    | "smooth"
            )
            || adj
                && matches!(
                    tail,
                    "hearted" | "minded" | "witted" | "tempered" | "natured" | "spirited"
                )
            || matches!(
                stem,
                "dark"
                    | "light"
                    | "pale"
                    | "bright"
                    | "deep"
                    | "vivid"
                    | "soft"
                    | "muted"
                    | "dull"
                    | "rich"
            ) && shade(tail))
    {
        return true;
    }
    if stem == "off"
        && nominal
        && matches!(
            tail,
            "balance"
                | "kilter"
                | "center"
                | "course"
                | "key"
                | "target"
                | "base"
                | "topic"
                | "site"
                | "duty"
                | "season"
                | "label"
                | "road"
                | "grid"
                | "screen"
        )
    {
        return true;
    }
    right.iter().any(|r| {
        r.pos == "VBN"
            && (noun
                && matches!(
                    r.lemma.as_str(),
                    "cap" | "coat" | "stain" | "soak" | "pack" | "block" | "bind" | "lock" | "wrap"
                )
                || matches!(
                    stem,
                    "well" | "ill" | "long" | "much" | "little" | "new" | "hard" | "half"
                ))
    })
}
