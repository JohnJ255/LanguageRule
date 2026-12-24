//! Hyphens can package a phrase as a single modifier. Distinguish
//! that use from a standalone noun, an action, and an open noun phrase.
//! These checks do not add either component to the spelling dictionary.
use super::common;
use crate::{Lexicon, Reading, Token};

fn tagged(rs: &[Reading], tag: &str) -> bool {
    rs.iter().any(|r| r.pos == tag)
}

fn singular(rs: &[Reading]) -> bool {
    rs.iter().any(|r| common(&r.pos))
}

// Bound combining stems are not necessarily words in isolation. Require
// a relational adjective on the right, not a plural or a free verb.
pub(super) fn combining(lex: &Lexicon, base: &str, tail: &str) -> bool {
    matches!(
        base.to_ascii_lowercase().as_str(),
        "socio" | "ethno" | "geo" | "psycho" | "techno" | "politico" | "historico"
    ) && tail.len() >= 6
        && tail.bytes().all(|c| c.is_ascii_lowercase())
        && ["ic", "ical", "ous", "al", "istic", "ary"]
            .iter()
            .any(|s| tail.ends_with(s))
        && tagged(&lex.analyze(tail), "JJ")
}

// An open noun can take number, a determiner or a preposition. A
// following head ("middle-school student") reverses the analysis.
fn open_pair(first: &str, noun: &str) -> bool {
    match noun {
        "school" => matches!(
            first,
            "high" | "middle" | "elementary" | "primary" | "secondary" | "public" | "private"
        ),
        "drive" | "disk" | "memory" => matches!(first, "flash" | "hard" | "floppy" | "external"),
        "stop" | "station" | "ticket" | "route" => matches!(
            first,
            "bus" | "train" | "tram" | "subway" | "metro" | "railway"
        ),
        "fiction" => matches!(first, "science" | "historical" | "literary" | "crime"),
        _ => false,
    }
}

pub(super) fn open_noun(
    stem: &str,
    right: &[Reading],
    previous: Option<&Token>,
    next: Option<&Token>,
) -> bool {
    previous
        .is_some_and(|p| p.has("DT") || p.has("PRP$") || p.has("IN") || p.has("VB") || p.has("CD"))
        && next.is_none_or(|n| {
            n.has("IN") || n.has("CC") || n.has("RB") || n.has("MD") || n.has("VB") && !n.has("NN")
        })
        && right
            .iter()
            .any(|r| (common(&r.pos) || r.pos == "NNS") && open_pair(stem, &r.lemma))
}

fn length_unit(lemma: &str) -> bool {
    matches!(
        lemma,
        "inch"
            | "foot"
            | "yard"
            | "mile"
            | "meter"
            | "kilometer"
            | "millimeter"
            | "centimeter"
            | "block"
            | "page"
            | "line"
    )
}

// Semantic classes of material, process and source, each requiring
// an appropriate nominal head. A pair of arbitrary dictionary nouns
// provides no evidence for a technical term.
fn classifier(stem: &str, tail: &str) -> bool {
    match tail {
        "hide" | "skin" | "leather" | "fur" | "wool" | "hair" => matches!(
            stem,
            "cow"
                | "horse"
                | "buffalo"
                | "sheep"
                | "goat"
                | "camel"
                | "snake"
                | "bear"
                | "fox"
                | "rabbit"
                | "deer"
                | "lamb"
                | "pig"
                | "calf"
        ),
        "order" | "delivery" | "payment" => matches!(
            stem,
            "custom" | "mail" | "phone" | "cash" | "express" | "air" | "home" | "advance"
        ),
        "discharge" | "flow" | "supply" | "exchange" | "pressure" | "transfer" => matches!(
            stem,
            "gas"
                | "water"
                | "air"
                | "fuel"
                | "energy"
                | "heat"
                | "oil"
                | "power"
                | "current"
                | "electric"
                | "charge"
                | "blood"
                | "data"
        ),
        "domain" | "access" | "space" | "sector" | "service" | "record" | "interest" => matches!(
            stem,
            "public"
                | "private"
                | "open"
                | "restricted"
                | "limited"
                | "free"
                | "common"
                | "special"
        ),
        "system" | "panel" | "cell" | "power" | "energy" => matches!(
            stem,
            "solar" | "thermal" | "electric" | "atomic" | "nuclear" | "wind" | "hydro"
        ),
        "lamp" | "lantern" | "light" | "bulb" => matches!(
            stem,
            "magic" | "electric" | "oil" | "gas" | "street" | "traffic" | "signal"
        ),
        _ => false,
    }
}

// Number usually belongs on the head outside the hyphen, except for a
// standalone count label ("two-wheelers") or a magnitude ("fifty-odd").
fn count_label(right: &[Reading], next: Option<&Token>) -> bool {
    let object = next.is_none_or(|n| !n.has("NN") || n.has("IN"));
    right.iter().any(|r| {
        (common(&r.pos) || object && r.pos == "NNS")
            && matches!(
                r.lemma.as_str(),
                "wheeler"
                    | "seater"
                    | "sleeper"
                    | "decker"
                    | "footer"
                    | "pounder"
                    | "pointer"
                    | "timer"
            )
    })
}

fn measured(
    stem: &str,
    tail: &str,
    left: &[Reading],
    right: &[Reading],
    next: Option<&Token>,
) -> bool {
    if tagged(left, "CD") {
        return count_label(right, next)
            || tail == "odd"
                && tagged(right, "JJ")
                && next.is_some_and(|n| n.has("NNS") && !n.has("NNP"));
    }
    if !tagged(right, "JJ") || !matches!(tail, "long" | "high" | "deep" | "wide" | "thick" | "tall")
    {
        return false;
    }
    left.iter().any(|r| {
        r.pos == "NNS"
            && length_unit(&r.lemma)
            && (tail == "long" || !matches!(r.lemma.as_str(), "block" | "page" | "line"))
    }) || matches!(
        stem,
        "waist" | "ankle" | "knee" | "shoulder" | "chest" | "neck"
    ) && matches!(tail, "high" | "deep")
        && singular(left)
}

// Require a real predicate position for a finite or bare compound verb.
// A noun role alone would admit the same components in the wrong order.
fn action(stem: &str, right: &[Reading], previous: Option<&Token>, next: Option<&Token>) -> bool {
    let Some(p) = previous else { return false };
    let finite = (p.has("PRP_S")
        || p.has("NN") && !p.has("DT")
        || p.raw.starts_with(char::is_uppercase) && p.original_readings().is_empty())
        && !p.has("PRP$")
        && !p.has("VBD");
    let bare = p.has("MD") || p.has("TO");
    right.iter().any(|r| {
        (finite && matches!(r.pos.as_str(), "VBP" | "VBD" | "VBZ") || bare && r.pos == "VB")
            && match r.lemma.as_str() {
                "spray" | "dust" | "coat" | "paint" => {
                    matches!(
                        stem,
                        "pepper" | "water" | "oil" | "powder" | "sand" | "spray" | "rubber"
                    ) && next.is_some_and(|n| {
                        n.has("DT")
                            || n.has("NN")
                            || n.has("PRP")
                            || n.raw.starts_with(char::is_uppercase)
                    })
                }
                "fight" | "wrestle" | "box" => matches!(stem, "play" | "mock" | "shadow"),
                "dance" | "sing" | "act" => {
                    matches!(stem, "strip" | "tap" | "step" | "break" | "line" | "role")
                }
                _ => false,
            }
    })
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
    if stem.len() < 3 || tail.len() < 3 || tagged(right, "CD") {
        return false;
    }
    let prev = previous.map_or("", |p| p.lower.as_str());
    let noun = singular(left);
    let adj = tagged(left, "JJ");
    let nominal = singular(right);
    let adjective = tagged(right, "JJ");
    let head = next.is_some_and(|n| {
        n.has("NN")
            && !n.has("NNP")
            && !n.has("IN")
            && !n.has("CC")
            && !n.has("DT")
            && !n.has("PRP")
    });
    let described = head
        || next
            .is_some_and(|n| n.has("JJ") || n.has("NNP") || n.raw.starts_with(char::is_uppercase));
    let attribute = described
        || previous.is_some_and(|p| {
            p.has("CC")
                || p.has("RB")
                || p.readings.iter().any(|r| {
                    r.pos.starts_with("VB")
                        && matches!(
                            r.lemma.as_str(),
                            "be" | "feel" | "seem" | "look" | "stay" | "become" | "remain"
                        )
                })
        });
    // In "friendly-looking", -ly is part of an adjective, unlike
    // the adverb before a passive participle in "slowly painted".
    if adj && tail == "looking" && tagged(right, "VBG") && attribute {
        return true;
    }
    if stem.ends_with("ly") && tagged(left, "RB") {
        return false;
    }
    // A dimension describes an object, not how far someone travelled.
    // A following conjunction may connect two modifiers before the head.
    if (tagged(left, "CD")
        || described
        || next.is_some_and(|n| n.has("CC"))
        || attribute && previous.is_some_and(|p| !p.has("IN")))
        && measured(stem, tail, left, right, next)
    {
        return true;
    }
    if tagged(left, "CD") || tagged(left, "NNS") && !noun {
        return false;
    }
    if action(stem, right, previous, next) {
        return true;
    }
    // A completed process and its nominal patient can act together as
    // a modifier ("a recycled-paper envelope"). Insist on an inflected
    // verb and an actual external head; this does not license joining
    // a free participle to its object or arbitrarily pairing two nouns.
    // A mass noun can also have an unchanged plural reading (a unit
    // of measure). Reject only inflected plurals, not that homograph.
    if head
        && right.iter().any(|r| common(&r.pos) && r.lemma == tail)
        && !tagged(right, "CD")
        && !right.iter().any(|r| r.pos == "NNS" && r.lemma != tail)
        && stem.ends_with("ed")
        && left.iter().any(|r| r.pos == "VBN" && r.lemma != stem)
    {
        return true;
    }
    if head && nominal && (noun || adj) && (classifier(stem, tail) || open_pair(stem, tail)) {
        return true;
    }
    // A prefix for small versions of countable objects can also
    // introduce their plural. Require a dictionary number paradigm.
    if stem == "mini"
        && adj
        && right.iter().any(|r| {
            r.pos == "NNS" && r.lemma != tail && singular(&lex.analyze(&r.lemma))
                || matches!(r.pos.as_str(), "NN" | "NN:UN")
                    && !lex.generate(&r.lemma, |p| p == "NNS").is_empty()
        })
    {
        return true;
    }
    // Paired actions, coordinated opposites, and fixed directionals.
    if head
        && tagged(left, "VB")
        && (tagged(right, "RB")
            && matches!(stem, "come" | "go" | "stay" | "welcome" | "get" | "take")
            && matches!(tail, "here" | "there" | "home" | "back" | "away")
            || tagged(right, "VB")
                && matches!(
                    (stem, tail),
                    ("love", "hate")
                        | ("give", "take")
                        | ("push", "pull")
                        | ("buy", "sell")
                        | ("win", "lose")
                ))
    {
        return true;
    }
    if tail == "all"
        && tagged(right, "DT")
        && tagged(left, "VB")
        && matches!(stem, "catch" | "know" | "tell" | "cure" | "cover" | "end")
        && (head || previous.is_some_and(|p| p.has("DT") || p.has("PRP$") || p.has("JJ")))
    {
        return true;
    }
    if stem == "out"
        && tagged(left, "RP")
        && tail == "there"
        && tagged(right, "RB")
        && (head
            || matches!(
                prev,
                "very" | "really" | "pretty" | "quite" | "rather" | "too"
            ))
    {
        return true;
    }
    if tail == "fashion"
        && nominal
        && noun
        && previous.is_some_and(|p| p.has("VB") || p.has("PRP_O") || p.has("NN") && !head)
    {
        return true;
    }
    if adj
        && stem.strip_suffix('y') == Some(tail)
        && !head
        && nominal
        && matches!(prev, "go" | "went" | "to" | "for")
    {
        return true;
    }
    // Preposed quantity/quality differs from a comparative ranking.
    if head
        && left.iter().any(|r| {
            r.pos == "JJR"
                && matches!(
                    r.lemma.as_str(),
                    "high" | "low" | "fast" | "slow" | "long" | "short" | "early" | "late"
                )
        })
        && (tagged(right, "VBG")
            || nominal
                && matches!(
                    tail,
                    "degree"
                        | "level"
                        | "order"
                        | "cost"
                        | "speed"
                        | "risk"
                        | "quality"
                        | "price"
                        | "income"
                        | "rank"
                ))
    {
        return true;
    }
    if noun
        && adjective
        && matches!(
            tail,
            "oriented" | "focused" | "centered" | "driven" | "targeted"
        )
        && tagged(right, "VBN")
    {
        return true;
    }
    if previous.is_some_and(|p| p.has("CC")) || next.is_some_and(|n| n.has("CC")) {
        if stem == "well" && tagged(right, "VBN")
            || adj && super::roles::possessive(lex, tail, right, true)
        {
            return true;
        }
    }
    if !adjective || tagged(right, "NNS") {
        return false;
    }
    // Doneness can be predicated of a direct object ("order it ...").
    if stem == "medium"
        && matches!(tail, "rare" | "well")
        && previous.is_some_and(|p| p.has("NN") || p.has("PRP_O"))
    {
        return true;
    }
    attribute
        && (matches!(
            stem,
            "near" | "almost" | "super" | "ultra" | "extra" | "too"
        ) && tagged(left, "RB")
            || stem == "medium"
                && matches!(
                    tail,
                    "rare" | "well" | "dry" | "high" | "low" | "hot" | "hard" | "soft"
                )
            || noun
                && match tail {
                    "dry" => matches!(stem, "tinder" | "bone" | "dust"),
                    "cold" | "white" => matches!(stem, "ice" | "snow"),
                    "hot" | "red" => matches!(stem, "fire" | "blood"),
                    "hard" => matches!(stem, "stone" | "rock" | "iron"),
                    "black" => matches!(stem, "pitch" | "jet" | "coal"),
                    _ => false,
                })
}
