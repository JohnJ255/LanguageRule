//! A second source of evidence for compounds missing from the spelling
//! graph: productive derivation rather than a list of complete strings.
//! Both parts must already be spelled correctly. Only their own readings
//! may license this occurrence; no synthetic readings reach grammar rules.
use super::{common, roles::ordinal};
use crate::{Lexicon, Reading, Token};

fn has(readings: &[Reading], tag: &str) -> bool {
    readings.iter().any(|r| r.pos == tag)
}

fn noun(readings: &[Reading]) -> bool {
    readings.iter().any(|r| common(&r.pos))
}

// An agent noun can incorporate an object even without a following head.
// Recover the source verb from the *singular lemma*, verifying the resulting
// base rather than trusting -er (winter) or -or (mirror). Short roots need
// special care: cutter <- cut, driver <- drive, carrier <- carry.
fn derived_agent(lex: &Lexicon, lemma: &str) -> bool {
    let Some(root) = lemma
        .strip_suffix("er")
        .or_else(|| lemma.strip_suffix("or"))
    else {
        return false;
    };
    let verb = |base: &str| {
        base.len() >= 3
            && lex
                .analyze(base)
                .iter()
                .any(|r| r.pos == "VB" && r.lemma == base)
    };
    if verb(root) || verb(&format!("{root}e")) {
        return true;
    }
    if let Some(stem) = root.strip_suffix('i') {
        return verb(&format!("{stem}y"));
    }
    let bytes = root.as_bytes();
    let n = bytes.len();
    n >= 4
        && root.is_ascii()
        && bytes[n - 1] == bytes[n - 2]
        && !b"aeiou".contains(&bytes[n - 1])
        && verb(&root[..n - 1])
}

// Nominalized phrasal verbs carry number on the particle rather than the
// verb. The tagger may know "offs" only as VBZ or "ins" as a plural noun;
// verify RP on the stripped form before using the noun slot. Keep the
// verb + particle split after a modal or infinitive marker.
fn particle(
    lex: &Lexicon,
    tail: &str,
    left: &[Reading],
    right: &[Reading],
    previous: Option<&Token>,
    head: bool,
) -> bool {
    let base = tail.strip_suffix('s').unwrap_or(tail);
    if !matches!(
        base,
        "in" | "on" | "up" | "out" | "off" | "over" | "down" | "away" | "back"
    ) || previous.is_some_and(|p| p.has("MD") || p.has("TO"))
    {
        return false;
    }
    let plural = base != tail;
    if plural {
        if !has(&lex.analyze(base), "RP") {
            return false;
        }
    } else if !has(right, "RP") {
        return false;
    }
    if !plural && head && (has(left, "VBN") || has(left, "VBG")) {
        return true;
    }
    has(left, "VB")
        && (plural
            || previous.is_some_and(|p| p.has("DT") || p.has("PRP$") || p.has("JJ") || p.has("CD")))
}

// Prefixes selecting a category work on unseen stems. A nominal head or
// another adjective can follow a prefixed modifier, but an inflected verb
// after a prefix requiring a noun does not become one.
fn prefixed(stem: &str, tail: &str, right: &[Reading], modifier: bool) -> bool {
    let adjective = has(right, "JJ");
    let participle = has(right, "VBN") || has(right, "VBG");
    let nominal = noun(right) || has(right, "NNS");
    match stem {
        "non" => nominal || adjective || participle,
        "quasi" | "pseudo" | "neo" | "semi" => {
            adjective
                || participle
                || nominal && (modifier || super::constructions::abstract_head(tail))
        }
        // Degree prefixes are bound to the adjective, not to the
        // following noun. Their own POS can be missing or nominal.
        "ultra" | "super" | "extra" | "half" => {
            modifier && adjective && !has(right, "NNS") && !has(right, "CD")
        }
        "ever" => modifier && participle,
        "pre" | "post" | "anti" | "pro" | "counter" | "sub" => {
            adjective || modifier && (noun(right) || participle)
        }
        "multi" | "poly" | "cross" => modifier && (noun(right) || adjective),
        "over" | "under" => {
            adjective || noun(right) && (tail.ends_with("ness") || tail.ends_with("tion"))
        }
        "all" => modifier && (adjective || has(right, "NNS")),
        "ex" | "vice" => nominal && !has(right, "CD"),
        "co" | "re" => right
            .iter()
            .any(|r| r.pos.starts_with("VB") && r.lemma.len() >= 3),
        _ => false,
    }
}

// Scalar descriptions specify the measured property, not an arbitrary
// following noun. A short period qualifies, a short tern does not.
fn dimension(stem: &str, tail: &str) -> bool {
    match stem {
        "long" | "short" | "medium" => matches!(
            tail,
            "term"
                | "range"
                | "distance"
                | "period"
                | "duration"
                | "wave"
                | "wavelength"
                | "haul"
                | "sleeve"
                | "run"
                | "stay"
        ),
        "wide" | "narrow" | "broad" | "thin" | "thick" | "deep" | "shallow" => matches!(
            tail,
            "neck"
                | "leg"
                | "mouth"
                | "waist"
                | "body"
                | "angle"
                | "field"
                | "range"
                | "band"
                | "gauge"
                | "section"
                | "screen"
                | "water"
        ),
        "hot" | "cold" | "warm" | "cool" => matches!(
            tail,
            "air"
                | "water"
                | "weather"
                | "season"
                | "climate"
                | "fudge"
                | "chocolate"
                | "sauce"
                | "coffee"
                | "mat"
                | "temperature"
                | "storage"
                | "press"
        ),
        "high" | "low" | "large" | "small" | "big" => matches!(
            tail,
            "budget"
                | "value"
                | "return"
                | "rate"
                | "yield"
                | "flow"
                | "potential"
                | "output"
                | "input"
                | "strength"
                | "effort"
                | "demand"
                | "wage"
                | "growth"
                | "priority"
                | "dose"
                | "fat"
                | "carb"
                | "sugar"
                | "protein"
                | "salt"
                | "blood"
                | "temperature"
                | "noise"
                | "power"
                | "pitch"
                | "capacity"
                | "performance"
                | "mass"
                | "volume"
                | "scale"
                | "size"
                | "screen"
                | "picture"
                | "shot"
                | "ticket"
        ),
        _ => false,
    }
}

// The first component can identify the manner, instrument or source of
// an action. Finite clauses need subject evidence; a predicative passive
// ("was hand-painted") is not a simple past ("she hand-painted").
fn action(stem: &str, right: &[Reading], previous: Option<&Token>, next: Option<&Token>) -> bool {
    let subject = previous.is_some_and(|p| {
        // Ambiguous noun/verbs (like "try") must not promote a bare
        // imperative to the subject of an otherwise unlicensed compound.
        !p.has("DT")
            && !p.has("PRP$")
            && !p.has("VBD")
            && !p.has("VBZ")
            && (p.has("PRP")
                || p.has("NN") && (!p.has("VB") || next.is_some())
                || p.raw.starts_with(char::is_uppercase) && p.original_readings().is_empty())
    });
    let infinitive = previous.is_some_and(|p| p.has("TO") || p.has("MD"));
    right.iter().any(|r| {
        (subject && matches!(r.pos.as_str(), "VBD" | "VBP" | "VBZ") || infinitive && r.pos == "VB")
            && match stem {
                "speed" | "power" | "race" => matches!(
                    r.lemma.as_str(),
                    "walk" | "read" | "run" | "skate" | "date" | "swim"
                ),
                "rear" | "side" | "front" => matches!(r.lemma.as_str(), "end" | "swipe" | "load"),
                "out" => true,
                "copy" | "cut" => r.lemma == "paste",
                "hand" | "machine" | "steam" | "spray" | "pressure" | "laser" | "brush"
                | "spoon" | "bottle" | "finger" | "force" | "touch" | "screen" => matches!(
                    r.lemma.as_str(),
                    "wash"
                        | "paint"
                        | "dry"
                        | "clean"
                        | "feed"
                        | "print"
                        | "cut"
                        | "make"
                        | "sew"
                        | "pick"
                        | "deliver"
                        | "write"
                        | "sign"
                        | "type"
                        | "test"
                        | "train"
                ),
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
    let head = next.is_some_and(|n| n.has("NN") && !n.has("NNP"));
    let modifier = head
        || next
            .is_some_and(|n| n.has("JJ") || n.has("NNP") || n.raw.starts_with(char::is_uppercase));
    let adjective = has(left, "JJ");
    let singular = noun(left);
    if has(left, "CD") || stem.ends_with("ly") && has(left, "RB") {
        return false;
    }
    // The tagger and speller do not cover the same compounds. A tagged
    // inflection is independent evidence only after the spelling checks
    // for *both* parts; otherwise it could smuggle in a different locale.
    if lex.analyze(&format!("{stem}-{tail}")).iter().any(|r| {
        r.lemma.contains('-')
            && (common(&r.pos)
                || r.pos == "NNS"
                || r.pos == "JJ" && modifier
                || r.pos.starts_with("VB"))
    }) {
        return true;
    }
    if prefixed(stem, tail, right, modifier) {
        return true;
    }
    if stem.len() < 3 {
        return false;
    }
    // Comparative homographs (lower, further) also have verbal readings.
    // A particle alone is not evidence for that sense; require a tagged
    // whole compound in the branch above instead.
    if !has(left, "JJR") && !has(left, "RBR") && particle(lex, tail, left, right, previous, head) {
        return true;
    }
    if tail.len() < 3 {
        return false;
    }
    if action(stem, right, previous, next) {
        return true;
    }
    // The reflexive prefix can attach to a verb that is not itself
    // listed with the prefix. The infinitive slot and an independent
    // verb reading both matter: a noun converted to a verb ("chair")
    // alone is weak evidence, even after a modal.
    if stem == "self"
        && previous.is_some_and(|t| t.has("TO") || t.has("MD"))
        && !noun(right)
        && right.iter().any(|r| r.pos == "VB" && r.lemma == tail)
    {
        return true;
    }
    // A rank can combine with a superlative but not a comparative.
    // A second adjective or a proper noun may intervene before the head.
    if modifier
        && (ordinal(stem) && adjective && has(right, "JJS")
            || (has(left, "RBS") || has(left, "JJS")) && (has(right, "VBN") || has(right, "VBG")))
    {
        return true;
    }
    if head && adjective && noun(right) && dimension(stem, tail) {
        return true;
    }
    if tail == "only" && has(right, "RB") && (singular || has(left, "NNS")) {
        return true;
    }
    // Colour and intensity descriptions need a true relational suffix.
    if (singular || adjective)
        && (matches!(tail, "hued" | "tinted" | "toned" | "shaded" | "sized") && has(right, "JJ")
            || tail == "colored" && has(right, "VBN"))
    {
        return true;
    }
    if has(left, "VBG")
        && has(right, "JJ")
        && matches!(
            tail,
            "hot" | "cold" | "wet" | "dry" | "bright" | "loud" | "fast"
        )
    {
        return true;
    }
    // Some comparatives have an agent homograph (e.g. a person who
    // fasts). An ordinal ranks a superlative, never the object of -er.
    if !singular || ordinal(stem) && (has(right, "JJR") || has(right, "RBR")) {
        return false;
    }
    if right.iter().any(|r| {
        (common(&r.pos) || r.pos == "NNS")
            && derived_agent(lex, &r.lemma)
            // Before a noun the base verb may instead require a
            // participle. Stripping -er can invent a different verb
            // (cover -> cove, shower -> show) and displace the repair.
            && !(head && lex.analyze(&r.lemma).iter().any(|v| v.pos == "VB"))
    }) {
        return true;
    }
    // Predicates and isolated descriptors lack the usual following noun.
    // A productive right-hand affix is stronger evidence than JJ alone.
    if has(right, "JJ")
        && matches!(
            tail,
            "rich"
                | "poor"
                | "proof"
                | "resistant"
                | "sensitive"
                | "friendly"
                | "specific"
                | "aware"
                | "conscious"
                | "averse"
                | "dependent"
                | "intensive"
                | "related"
                | "prone"
                | "ready"
        )
    {
        return true;
    }
    // Verbal nouns such as "cutting" may be listed as a mass noun as
    // well as a gerund. Without a noun reading require a complement or a
    // transitive property: e.g. something that causes a change.
    if has(right, "VBG")
        && (noun(right) && previous.is_some_and(|p| !p.has("DT"))
            || next.is_some_and(|n| n.lower == "of")
            || right.iter().any(|r| {
                r.pos == "VBG"
                    && matches!(
                        r.lemma.as_str(),
                        "induce"
                            | "cause"
                            | "provoke"
                            | "produce"
                            | "generate"
                            | "reduce"
                            | "lower"
                            | "consume"
                            | "require"
                            | "inspire"
                            | "trigger"
                    )
            }))
    {
        return true;
    }
    if noun(right)
        && has(left, "VBG")
        && matches!(
            tail,
            "room"
                | "gown"
                | "area"
                | "place"
                | "zone"
                | "point"
                | "station"
                | "site"
                | "equipment"
                | "tool"
                | "machine"
                | "table"
                | "chair"
                | "board"
        )
    {
        return true;
    }
    head && noun(right)
        && (adjective && matches!(tail, "estate" | "propellant")
            || matches!(tail, "market" | "stock" | "energy"))
}
