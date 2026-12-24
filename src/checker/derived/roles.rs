//! Relations between the components of a productive compound. Both
//! spellings must be attested; inflection belongs to the semantic head.
use super::common;
use crate::{Lexicon, Reading, Speller, Token};

// A frequent participle can win by substitution over an omitted interior
// vowel ("used" vs "based"). For a missing letter in a relational
// modifier, preserve both edges and verify the derivation, the stem and
// a following noun. This is not another edit-distance graph traversal.
fn relational_gap(
    lex: &Lexicon,
    speller: &Speller,
    stem: &str,
    left: &[Reading],
    bad: &str,
) -> Option<String> {
    use super::super::entities::near;
    if !left.iter().any(|r| common(&r.pos)) || left.iter().any(|r| r.pos == "CD") {
        return None;
    }
    let chars = bad.chars().collect::<Vec<_>>();
    let mut result = None;
    for candidate in [
        "based",
        "driven",
        "funded",
        "powered",
        "focused",
        "oriented",
        "centered",
        "controlled",
        "activated",
        "operated",
        "filled",
        "related",
        "induced",
        "covered",
        "owned",
        "managed",
        "limited",
        "supported",
    ] {
        if candidate.len() != bad.len() + 1
            || candidate.as_bytes().first() != bad.as_bytes().first()
            || candidate.as_bytes().last() != bad.as_bytes().last()
            || !near(&chars, candidate)
            || !speller.accepts(candidate)
            || !lex.analyze(candidate).iter().any(|r| r.pos == "VBN")
        {
            continue;
        }
        let fixed = format!("{stem}-{candidate}");
        if !speller.forbidden(&fixed) && result.replace(fixed).is_some() {
            return None;
        }
    }
    result
}

// An independent noun has no following head for the ordinary modifier
// repair filter. Try only adjacent swaps and accidental doubling on one
// unknown ASCII component outside relational modifiers.
// The corrected form must be unambiguous and licensed at this occurrence.
pub(super) fn repair(
    lex: &Lexicon,
    speller: &Speller,
    base: &str,
    tail: &str,
    left_known: bool,
    previous: Option<&Token>,
    next: Option<&Token>,
) -> Option<String> {
    let bad = if left_known { tail } else { base };
    if !(4..=16).contains(&bad.len()) || tail.starts_with(char::is_uppercase) {
        return None;
    }
    let stem = base.to_ascii_lowercase();
    let anchor = lex.analyze(if left_known { &stem } else { tail });
    // A swap can produce two valid components. A spelling attested as a
    // whole outranks a productive interpretation (e.g. two gerunds).
    // Keep searching after a tie, but never pick between equal witnesses.
    let mut result = None;
    let mut attested = false;
    let mut tied = false;
    for i in 1..bad.len() {
        let mut bytes = bad.to_ascii_lowercase().into_bytes();
        if bytes[i] == bytes[i - 1] {
            if i > 1 && bytes[i - 2] == bytes[i] {
                continue;
            }
            bytes.remove(i);
        } else {
            bytes.swap(i, i - 1);
        }
        let candidate = String::from_utf8(bytes).ok()?;
        if !speller.accepts(&candidate) || speller.forbidden(&candidate) {
            continue;
        }
        let readings = lex.analyze(&candidate);
        let (first, last, left, right) = if left_known {
            (&stem[..], &candidate[..], &anchor, &readings)
        } else {
            (&candidate[..], tail, &readings, &anchor)
        };
        if first == last {
            continue;
        }
        let fixed = if left_known {
            format!("{base}-{candidate}")
        } else if base.starts_with(char::is_uppercase) {
            format!("{}-{tail}", crate::morphology::title(&candidate))
        } else {
            format!("{candidate}-{tail}")
        };
        if speller.forbidden(&fixed) {
            continue;
        }
        let whole = speller.accepts(&fixed);
        // A cardinal licenses many unrelated count nouns. An initial
        // swap changes the stem onset, and can preempt a much stronger
        // internal omission. Leave these to the normal ranked spelling
        // search unless the whole compound is itself attested.
        if !whole && left_known && i == 1 && left.iter().any(|r| r.pos == "CD") {
            continue;
        }
        if !whole && (attested || !super::licensed(lex, first, last, left, right, previous, next)) {
            continue;
        }
        if result.is_none() || whole && !attested {
            result = Some(fixed);
            attested = whole;
            tied = false;
        } else {
            tied = true;
        }
    }
    if !attested && left_known && next.is_some_and(|n| n.has("NN") && !n.has("NNP") && !n.has("IN"))
    {
        if let Some(fixed) = relational_gap(lex, speller, base, &anchor, bad) {
            let (_, candidate) = fixed.split_once('-')?;
            if super::licensed(
                lex,
                &stem,
                candidate,
                &anchor,
                &lex.analyze(candidate),
                previous,
                next,
            ) {
                return Some(fixed);
            }
        }
    }
    result.filter(|_| !tied)
}

fn nominal(r: &Reading) -> bool {
    common(&r.pos) || r.pos == "NNS"
}

// Some metric prefixes have no standalone entry. Do not bypass the
// dictionary for the measured property, or treat these as productive
// first nouns in unrelated constructions. The caller checked casing,
// the forbidden list and the spelling of the right component.
pub(super) fn bound_scale(lex: &Lexicon, base: &str, tail: &str) -> bool {
    tail == "sized"
        && matches!(
            base.to_ascii_lowercase().as_str(),
            "femto" | "pico" | "nano" | "micro" | "milli" | "macro" | "mega" | "giga"
        )
        && lex
            .analyze(tail)
            .iter()
            .any(|r| r.pos == "VBN" && r.lemma == "size")
}

// A participle can also be a possessive adjective ("having X").
// Prefer the dictionary lemma: sided -> side, bodied -> body, legged
// -> leg. Some forms such as haired have only an adjective reading.
pub(super) fn possessive(lex: &Lexicon, tail: &str, right: &[Reading], counted: bool) -> bool {
    let Some(root) = tail.strip_suffix("ed") else {
        return false;
    };
    let noun = |base: &str| {
        // "red" is not a derivation from the note "re". Require
        // a full stem, not a letter name or a short particle.
        if base.len() < 3 {
            return false;
        }
        // A number counts components rather than processes. The tag
        // VBN on its own cannot distinguish "four-sided" from "four-paid".
        (!counted
            || matches!(
                base,
                "side"
                    | "edge"
                    | "corner"
                    | "point"
                    | "angle"
                    | "face"
                    | "facet"
                    | "prong"
                    | "blade"
                    | "wheel"
                    | "door"
                    | "seat"
                    | "engine"
                    | "layer"
                    | "tier"
                    | "floor"
                    | "level"
                    | "wall"
                    | "room"
                    | "bed"
                    | "story"
                    | "page"
                    | "head"
                    | "eye"
                    | "hand"
                    | "arm"
                    | "finger"
                    | "toe"
                    | "foot"
                    | "leg"
                    | "ear"
                    | "wing"
                    | "horn"
                    | "tail"
                    | "tooth"
                    | "heart"
                    | "star"
            ))
            && lex.analyze(base).iter().any(|r| common(&r.pos))
    };
    if right.iter().any(|r| r.pos == "VBN" && noun(&r.lemma)) {
        return true;
    }
    // Adjectives without a verbal reading can have a changed stem.
    // Do not treat any -ed string as a word: the full adjective as
    // well as the reconstructed possession must have a lexical entry.
    right.iter().any(|r| r.pos == "JJ")
        && (noun(root)
            || noun(&format!("{root}e"))
            || root
                .strip_suffix('i')
                .is_some_and(|s| noun(&format!("{s}y")))
            || root.len() > 3
                && root.is_ascii()
                && root.as_bytes()[root.len() - 1] == root.as_bytes()[root.len() - 2]
                && noun(&root[..root.len() - 1]))
}

// Ordinary verbs converted to count nouns are poor evidence of a
// reflexive action (chair, table). Use nominal morphology and semantic
// classes of uncountable attitudes or mental actions instead.
fn reflexive(lex: &Lexicon, tail: &str, right: &[Reading]) -> bool {
    if right.iter().any(|r| r.pos == "VBG") {
        return true;
    }
    if !right
        .iter()
        .any(|r| matches!(r.pos.as_str(), "NN:U" | "NN:UN"))
    {
        return false;
    }
    // Recover a verb before accepting short, ambiguous suffixes:
    // grow -> growth, deny -> denial, injure -> injury.
    let verb = |s: &str| lex.analyze(s).iter().any(|r| r.pos == "VB");
    tail.strip_suffix("th").is_some_and(verb)
        || tail
            .strip_suffix("ial")
            .is_some_and(|s| verb(&format!("{s}y")))
        || tail
            .strip_suffix("al")
            .is_some_and(|s| verb(s) || verb(&format!("{s}e")))
        || tail
            .strip_suffix('y')
            .is_some_and(|s| verb(s) || verb(&format!("{s}e")))
        || ["ity", "ship", "hood", "ism", "dom", "acy", "ysis", "pathy"]
            .iter()
            .any(|suffix| tail.len() > suffix.len() + 3 && tail.ends_with(suffix))
        || matches!(
            tail,
            "knowledge"
                | "deceit"
                | "will"
                | "disgust"
                | "blame"
                | "hate"
                | "hatred"
                | "love"
                | "contempt"
                | "pity"
                | "abuse"
                | "neglect"
                | "regard"
                | "review"
                | "report"
                | "command"
                | "reward"
                | "aid"
                | "repair"
                | "praise"
                | "distrust"
        )
}

pub(super) fn property(
    lex: &Lexicon,
    stem: &str,
    tail: &str,
    left: &[Reading],
    right: &[Reading],
    attribute: bool,
    head: bool,
) -> bool {
    if stem == "self" && reflexive(lex, tail, right) {
        return true;
    }
    if !attribute || stem.ends_with("ly") && left.iter().any(|r| r.pos == "RB") {
        return false;
    }
    let counted = left.iter().any(|r| r.pos == "CD");
    let noun = !counted && left.iter().any(|r| common(&r.pos));
    let adjective = left.iter().any(|r| r.pos == "JJ");
    // Materials can be tagged as both JJ and NN. In predicate position
    // do not confuse an instrument/material with a property of a part.
    let quality = adjective
        && (head
            || !noun
            || super::classes::shade(stem)
            || matches!(
                stem,
                "long"
                    | "short"
                    | "wide"
                    | "narrow"
                    | "thin"
                    | "thick"
                    | "large"
                    | "small"
                    | "round"
                    | "square"
                    | "flat"
                    | "solid"
                    | "light"
                    | "dark"
            ));
    if (quality || counted) && possessive(lex, tail, right, counted) {
        return true;
    }
    // These adjectives take a thematic complement, not an arbitrary
    // coordinated adjective ("cost-conscious", "risk-averse").
    if noun
        && right.iter().any(|r| r.pos == "JJ")
        && matches!(
            tail,
            "oriented"
                | "focused"
                | "centered"
                | "conscious"
                | "aware"
                | "averse"
                | "prone"
                | "sensitive"
                | "dependent"
                | "specific"
                | "resistant"
                | "friendly"
                | "free"
                | "proof"
                | "ready"
                | "intensive"
                | "rich"
                | "poor"
        )
    {
        return true;
    }
    // A common noun can be the instrument, agent or object of a
    // participle before a noun. A copula alone does not establish that
    // relation. For predicates require evidence of a source of energy,
    // control, contents or affliction, not an arbitrary passive action.
    if noun
        && right.iter().any(|r| {
            head && matches!(r.pos.as_str(), "VBN" | "VBG")
                || r.pos == "VBN"
                    && matches!(
                        r.lemma.as_str(),
                        "power"
                            | "drive"
                            | "fuel"
                            | "heat"
                            | "charge"
                            | "operate"
                            | "activate"
                            | "control"
                            | "fill"
                            | "ride"
                            | "plague"
                            | "infest"
                    )
        })
    {
        return true;
    }
    // Adjectival sources (solar, electric) require a passive transformation.
    !counted
        && adjective
        && right.iter().any(|r| {
            r.pos == "VBN"
                && matches!(
                    r.lemma.as_str(),
                    "power"
                        | "drive"
                        | "fuel"
                        | "heat"
                        | "charge"
                        | "operate"
                        | "rate"
                        | "rank"
                        | "score"
                        | "price"
                        | "grade"
                )
        })
}

// An agent incorporates its object or instrument (ticket-holder,
// wheelchair-users). Not every noun ending in -er has this behaviour.
fn agent(lemma: &str) -> bool {
    matches!(
        lemma,
        "user"
            | "broker"
            | "taker"
            | "giver"
            | "maker"
            | "keeper"
            | "holder"
            | "owner"
            | "seeker"
            | "lover"
            | "eater"
            | "watcher"
            | "reader"
            | "seller"
            | "buyer"
            | "collector"
            | "breaker"
            | "pleaser"
            | "wearer"
            | "hunter"
            | "catcher"
    )
}

fn body_region(s: &str) -> bool {
    matches!(
        s,
        "arm"
            | "forearm"
            | "torso"
            | "back"
            | "chest"
            | "waist"
            | "hip"
            | "leg"
            | "thigh"
            | "calf"
            | "shin"
            | "knee"
            | "neck"
    )
}

pub(super) fn ordinal(s: &str) -> bool {
    matches!(
        s,
        "first"
            | "second"
            | "third"
            | "fourth"
            | "fifth"
            | "sixth"
            | "seventh"
            | "eighth"
            | "ninth"
            | "tenth"
            | "eleventh"
            | "twelfth"
    ) || s.ends_with("teenth")
        || s.ends_with("tieth")
}

pub(super) fn licensed(
    stem: &str,
    tail: &str,
    left: &[Reading],
    right: &[Reading],
    previous: Option<&Token>,
    head: bool,
    attribute: bool,
) -> bool {
    // Number names also have noun readings. They count agents instead
    // of supplying their object; leave them to the numbered-unit rules.
    let noun = left.iter().any(|r| common(&r.pos)) && !left.iter().any(|r| r.pos == "CD");
    let adj = left.iter().any(|r| r.pos == "JJ");
    let singular = right.iter().any(|r| common(&r.pos));
    let adjective = right.iter().any(|r| r.pos == "JJ");
    let verb = right.iter().any(|r| r.pos == "VB");
    let prev = previous.map_or("", |p| p.lower.as_str());

    // A method or instrument can modify a bare infinitive. Do not
    // extend this to all N + VB: animal names and calls also have
    // nominal and verbal readings.
    if (prev == "to" || previous.is_some_and(|p| p.has("MD")))
        && noun
        && verb
        && matches!(
            stem,
            "hand"
                | "touch"
                | "spoon"
                | "bottle"
                | "machine"
                | "brush"
                | "spray"
                | "pressure"
                | "steam"
                | "laser"
                | "screen"
                | "force"
                | "finger"
        )
    {
        return true;
    }

    // Intervals can be relative to a recurring event. A number or
    // quantity still selects a singular unit inside the modifier.
    if head
        && singular
        && (left.iter().any(|r| r.pos == "IN")
            && matches!(stem, "between" | "after" | "before")
            && matches!(
                tail,
                "meal"
                    | "class"
                    | "school"
                    | "work"
                    | "game"
                    | "session"
                    | "shift"
                    | "practice"
                    | "dinner"
                    | "lunch"
                    | "breakfast"
            )
            || adj
                && matches!(stem, "late" | "early" | "mid")
                && matches!(tail, "hour" | "day" | "week" | "month" | "year" | "season")
            || adj
                && matches!(stem, "single" | "double" | "multiple" | "twin")
                && matches!(
                    tail,
                    "room"
                        | "bedroom"
                        | "bed"
                        | "door"
                        | "seat"
                        | "story"
                        | "floor"
                        | "family"
                        | "parent"
                        | "engine"
                        | "lane"
                )
            || adj
                && matches!(
                    stem,
                    "rainy" | "sunny" | "snowy" | "windy" | "stormy" | "foggy"
                )
                && matches!(tail, "day" | "weather" | "night" | "season")
            || adj
                && matches!(stem, "good" | "bad" | "poor" | "ill")
                && matches!(
                    tail,
                    "faith"
                        | "will"
                        | "taste"
                        | "judgment"
                        | "health"
                        | "conduct"
                        | "intent"
                        | "humor"
                        | "nature"
                ))
    {
        return true;
    }

    // Duration is measured in time units, not arbitrary plurals.
    if tail == "long"
        && adjective
        && attribute
        && left.iter().any(|r| {
            nominal(r)
                && matches!(
                    r.lemma.as_str(),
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
        })
    {
        return true;
    }

    // A comparative modifies a participle before the noun, not a
    // coordinate noun or a finite verb. Keep ordinary -ly adverbs out.
    if head
        && matches!(stem, "less" | "more" | "most" | "least" | "better" | "best")
        && left
            .iter()
            .any(|r| matches!(r.pos.as_str(), "RBR" | "RBS" | "JJR" | "JJS"))
        && right
            .iter()
            .any(|r| matches!(r.pos.as_str(), "VBG" | "VBN"))
    {
        return true;
    }
    if head
        && adj
        && singular
        && (ordinal(stem)
            && matches!(
                tail,
                "degree"
                    | "floor"
                    | "story"
                    | "order"
                    | "round"
                    | "rank"
                    | "class"
                    | "stage"
                    | "tier"
            )
            || matches!(
                stem,
                "top" | "bottom" | "mid" | "middle" | "upper" | "lower"
            ) && matches!(tail, "floor" | "deck" | "tier" | "shelf" | "row" | "level")
            || matches!(stem, "same" | "opposite" | "mixed" | "single")
                && matches!(
                    tail,
                    "sex" | "gender" | "race" | "age" | "faith" | "language"
                )
            || matches!(stem, "single" | "double" | "multiple" | "multi" | "mixed")
                && matches!(tail, "serve" | "serving" | "use" | "dose" | "portion"))
    {
        return true;
    }
    if attribute
        && adj
        && right.iter().any(|r| r.pos == "VBG" && r.lemma == "lean")
        && matches!(stem, "left" | "right" | "liberal" | "conservative")
    {
        return true;
    }

    // Prefixes have different selection restrictions. In particular a
    // reduced scale takes a nominal unit, a prior action a participle.
    if matches!(stem, "anti" | "pro") && adj && adjective && attribute
        || stem == "pre" && adj && right.iter().any(|r| r.pos == "VBN")
        || stem == "mid" && adj && singular && body_region(tail)
        || matches!(stem, "micro" | "macro" | "mini" | "bio")
            && noun
            && right.iter().any(|r| {
                nominal(r)
                    && matches!(
                        (stem, r.lemma.as_str()),
                        (
                            "bio",
                            "resource"
                                | "fuel"
                                | "energy"
                                | "material"
                                | "product"
                                | "waste"
                                | "plastic"
                                | "technology"
                                | "industry"
                                | "science"
                        ) | (
                            "micro" | "macro" | "mini",
                            "apartment"
                                | "studio"
                                | "house"
                                | "home"
                                | "unit"
                                | "loan"
                                | "business"
                                | "enterprise"
                                | "market"
                                | "system"
                                | "economy"
                                | "climate"
                                | "organism"
                                | "habitat"
                                | "chip"
                        )
                    )
            })
    {
        return true;
    }

    if noun && right.iter().any(|r| nominal(r) && agent(&r.lemma)) {
        return true;
    }
    // Activity nouns need no following nominal head. License only
    // object-taking actions, or manners of a physical activity.
    if right.iter().any(|r| {
        r.pos == "VBG"
            && (noun
                && matches!(
                    r.lemma.as_str(),
                    "switch"
                        | "mix"
                        | "share"
                        | "trade"
                        | "swap"
                        | "collect"
                        | "print"
                        | "cut"
                        | "test"
                        | "hunt"
                        | "watch"
                )
                || adj
                    && matches!(stem, "skinny" | "nude" | "free" | "deep" | "shallow")
                    && matches!(r.lemma.as_str(), "dip" | "dive" | "swim"))
    }) {
        return true;
    }
    // Adverbial -wise expresses manner or viewpoint, not an attributive
    // noun pair. Require a nominal stem and an adverbial position.
    if noun
        && tail == "wise"
        && adjective
        && !head
        && previous.is_none_or(|p| p.has("VB") || p.has("PRP") || p.has("NN") || p.has("RB"))
    {
        return true;
    }

    // Contrastive dimensions: a technical axis or coordinated sensory
    // conditions. Unlike paired professions these are not two roles.
    if head
        && noun
        && singular
        && matches!(
            (stem, tail),
            ("acid", "base" | "alkali")
                | ("supply", "demand")
                | ("cost", "benefit")
                | ("risk", "reward" | "benefit")
        )
        || adj
            && adjective
            && stem != tail
            && matches!(stem, "deaf" | "blind")
            && matches!(tail, "blind" | "deaf" | "mute")
    {
        return true;
    }
    if left.iter().any(|r| r.pos == "JJR" && r.lemma == "high")
        && right.iter().any(|r| nominal(r) && r.lemma == "up")
    {
        return true;
    }

    // Directional gestures and buildings named for the activity they
    // accommodate can be count nouns or verbs in their own right.
    if adj
        && matches!(stem, "side" | "back")
        && right.iter().any(|r| {
            (nominal(r) || r.pos.starts_with("VB"))
                && matches!(r.lemma.as_str(), "eye" | "glance" | "look")
        })
        || left.iter().any(|r| r.pos == "VB")
            && matches!(
                stem,
                "change" | "wash" | "bath" | "smoke" | "pack" | "brew" | "cook"
            )
            && right
                .iter()
                .any(|r| nominal(r) && matches!(r.lemma.as_str(), "house" | "room"))
    {
        return true;
    }
    // A bare verb after an infinitive or modal can incorporate the
    // recipient of a targeted action. Do not license noun-noun uses.
    noun && verb
        && (prev == "to" || previous.is_some_and(|p| p.has("MD")))
        && matches!(stem, "nerd" | "geek" | "fan" | "reader" | "voter")
        && matches!(tail, "snipe" | "bait" | "target" | "shame")
}
