//! English verb complements. A bare infinitive may also be a noun,
//! so require evidence on both sides of the candidate.
use super::{emit, exact, unique, Finding, Replacement, Token};

mod adjunct;

fn subject_agrees(subject: &Token, tag: &str) -> bool {
    // A possessive may carry another dictionary reading ("his" as NNS).
    // It introduces a noun phrase, not the subject of a control verb.
    if subject.has("PRP$") || subject.has("POS") {
        return false;
    }
    if subject.has("PRP_S") {
        return true;
    }
    let plural = exact(subject, "NNS") || exact(subject, "NNPS");
    // NN:UN includes count nouns with a mass sense ("a guard" vs
    // "on guard"). Only admit that reading at the head of a singular NP.
    let singular = exact(subject, "NN")
        || exact(subject, "NNP")
        || exact(subject, "NN:UN") && subject.chunks.contains(&"E-NP-singular");
    match tag {
        // Past tense does not require a number choice. Admit a collective
        // with both NN and NNS readings only at a confirmed nominal head.
        "VBD" => {
            plural != singular
                || plural && singular && subject.chunks.iter().any(|tag| tag.starts_with("E-NP-"))
        }
        "VBP" => plural && !singular,
        "VBZ" => singular && !plural,
        _ => false,
    }
}

fn companion(tail: &[Token]) -> bool {
    match tail {
        [person, ..] if person.has("PRP_O") || person.has("NNP") => true,
        [det, noun, ..] if det.has("DT") || det.has("PRP$") => {
            noun.has("NN")
                || noun.has("JJ") && tail.get(2).is_some_and(|t| t.has("NN"))
                || adjunct::modified_companion(tail)
        }
        [group, ..] => group.has("NNS") && !group.has("VB"),
        _ => false,
    }
}

// Require a compatible pair, not just any adverb to the right of a homonym.
// A following bare noun could instead be the head ("turn back time").
fn directional(verb: &Token, particle: &Token, tail: &[Token]) -> bool {
    (particle.has("RB") || particle.has("RP"))
        && matches!(
            (verb.lower.as_str(), particle.lower.as_str()),
            (
                "turn" | "go" | "come" | "walk" | "drive" | "head" | "move",
                "back"
            ) | ("turn" | "walk" | "drive" | "move", "away" | "around")
                | ("walk" | "drive" | "move" | "go", "on")
                | ("stay" | "remain", "behind")
        )
        && adjunct::after_particle(tail)
}

fn complement(lemma: &str, verb: &Token, object: &Token, tail: &[Token]) -> bool {
    let next = tail.first();
    let controlled = matches!(lemma, "intend" | "decide" | "agree" | "promise" | "refuse");
    if controlled {
        let takes_companion = match (verb.lower.as_str(), object.lower.as_str()) {
            ("wait", "for") | ("stay" | "remain" | "live" | "wait" | "sit" | "stand", "with") => {
                true
            }
            // A mass noun can itself be the object of "promise", "agree"
            // or "refuse": "They refused work with the agency."
            ("travel" | "work", "with") => matches!(lemma, "decide" | "intend"),
            _ => false,
        };
        if takes_companion && object.has("IN") {
            return companion(tail);
        }
    }
    // "plan travel" may name an activity, but "plan [turn back]"
    // contains a separate, licensed particle and a closed complement.
    if (controlled || lemma == "plan") && directional(verb, object, tail) {
        return true;
    }
    // A preposition alone is not evidence: "plan work on ...", "plan
    // travel to ..." and "offer help to ..." can have nominal objects.
    if matches!(
        object.lower.as_str(),
        "in" | "at" | "on" | "near" | "outside" | "inside"
    ) {
        // Stative predicates take a location rather than a destination.
        // A complete locative complement is stronger evidence than a
        // following particle alone. Avoid "plan work in" and "plan travel in".
        return controlled
            && matches!(
                verb.lower.as_str(),
                "stay"
                    | "remain"
                    | "live"
                    | "reside"
                    | "sleep"
                    | "sit"
                    | "wait"
                    | "stand"
                    | "settle"
            )
            && object.has("IN")
            && next.is_some_and(|n| n.has("NN") || n.has("DT") || n.has("PRP$"));
    }
    if matches!(
        object.lower.as_str(),
        "to" | "into" | "from" | "toward" | "towards"
    ) {
        return matches!(
            lemma,
            "decide" | "agree" | "intend" | "promise" | "plan" | "refuse"
        ) && matches!(
            verb.lower.as_str(),
            "move"
                | "go"
                | "come"
                | "relocate"
                | "return"
                | "fly"
                | "walk"
                | "leave"
                | "travel"
                | "drive"
                | "sail"
                | "head"
                | "emigrate"
                | "migrate"
        ) && !(lemma == "plan"
            && matches!(verb.lower.as_str(), "travel" | "leave" | "return"));
    }
    if matches!(
        object.lower.as_str(),
        "before" | "after" | "when" | "once" | "until"
    ) {
        return matches!(
            verb.lower.as_str(),
            "leave"
                | "arrive"
                | "return"
                | "go"
                | "stay"
                | "wait"
                | "start"
                | "stop"
                | "finish"
                | "depart"
        ) && matches!(lemma, "decide" | "agree" | "intend" | "promise");
    }
    (object.has("PRP_O")
        || object.has("PRP$")
        || matches!(object.lower.as_str(), "a" | "an" | "the"))
        && matches!(
            lemma,
            "decide"
                | "agree"
                | "refuse"
                | "promise"
                | "plan"
                | "intend"
                | "manage"
                | "attempt"
                | "hesitate"
                | "struggle"
                | "pretend"
                | "fail"
        )
}

// A past form can itself be a different infinitive. Distinguish "see"
// from "saw" only for a closed object phrase denoting a visible event
// or phenomenon, not a material, tool, person or cutting instruction.
fn visible_event(object: &[Token]) -> bool {
    let [modifiers @ .., noun] = object else {
        return false;
    };
    let modifiers = match modifiers {
        [det, rest @ ..] if det.has("DT") || det.has("PRP$") => rest,
        rest => rest,
    };
    modifiers.len() <= 2
        && modifiers.iter().all(|t| {
            t.has("JJ")
                && !matches!(
                    t.lower.as_str(),
                    "wooden" | "metal" | "plastic" | "paper" | "glass"
                )
        })
        && noun.readings.iter().any(|r| {
            r.pos.starts_with("NN")
                && matches!(
                    r.lemma.as_str(),
                    "light"
                        | "flash"
                        | "lightning"
                        | "rainbow"
                        | "sunrise"
                        | "sunset"
                        | "eclipse"
                        | "moon"
                        | "star"
                        | "comet"
                        | "meteor"
                        | "aurora"
                        | "mirage"
                        | "glow"
                        | "signal"
                        | "reflection"
                        | "accident"
                        | "explosion"
                        | "performance"
                        | "concert"
                        | "movie"
                        | "film"
                        | "show"
                        | "match"
                )
        })
}

fn past_question(ts: &[Token], out: &mut Vec<Finding>) {
    let question = match ts {
        [quote, rest @ ..] if matches!(quote.raw, "“" | "‘" | "\"" | "'" | "—") => rest,
        _ => ts,
    };
    let [did, subject, rest @ ..] = question else {
        return;
    };
    if did.lower != "did" {
        return;
    }
    // Indefinite subjects are PRP or mass nouns in the English dictionary,
    // not the person/number-tagged PRP_S series.
    let indefinite = matches!(
        subject.lower.as_str(),
        "anyone" | "anybody" | "someone" | "somebody" | "everyone" | "everybody" | "nobody"
    ) && (subject.has("PRP") || subject.has("NN"));
    let rest = match rest {
        [one, tail @ ..] if subject.lower == "no" && one.lower == "one" => tail,
        _ if indefinite || subject.has("PRP_S") => rest,
        _ => return,
    };
    let predicate = match rest {
        [adv, rest @ ..]
            if adv.has("RB")
                && matches!(
                    adv.lower.as_str(),
                    "really" | "ever" | "already" | "just" | "also" | "not"
                ) =>
        {
            rest
        }
        _ => rest,
    };
    let [verb, tail @ ..] = predicate else {
        return;
    };
    if !exact(verb, "VBD") || !verb.raw.starts_with(char::is_lowercase) {
        return;
    }
    // Direct speech may continue with a closing quote and attribution.
    let Some(end) = tail.iter().position(|t| t.raw == "?") else {
        return;
    };
    let Some(base) = unique(
        verb.readings
            .iter()
            .filter(|r| r.pos == "VBD")
            .map(|r| r.lemma.clone()),
    ) else {
        return;
    };
    if base == "be" || base == verb.lower {
        return;
    }
    let id = if exact(verb, "VB") || exact(verb, "VBP") {
        if verb.lower != "saw" || base != "see" || !visible_event(&tail[..end]) {
            return;
        }
        "DO_VBZ_AMBIGUOUS_VERB"
    } else if predicate.len() != rest.len() {
        "DID_PAST"
    } else {
        "DO_VBZ"
    };
    // Preserve the imported warning when present. Its sentence-start
    // pattern cannot look past a quotation mark or an intervening adverb.
    // Keep the same ID for that extension so disabledRules still applies.
    if let Some(f) = out
        .iter_mut()
        .find(|f| f.rule.id == id && f.span == (verb.start..verb.end))
    {
        if f.replacements.is_empty() {
            f.replacements.push(Replacement { value: base });
        }
    } else if question.len() != ts.len()
        || predicate.len() != rest.len()
        || indefinite
        || subject.lower == "no"
    {
        emit(
            out,
            verb,
            id,
            false,
            "After “did”, consider using the base form of the verb.",
            base,
        );
    }
}

// Neither "want leave" nor "plan return" excludes a nominal object.
// Preserve both readings and only offer a conditional suggestion for a
// time of movement or a concrete destination, outside work/leave contexts.
fn motion(lemma: &str, ts: &[Token], index: usize) -> bool {
    let [_, _, verb, prep, tail @ ..] = &ts[index..] else {
        return false;
    };
    if !verb.has("NN") {
        return false;
    }
    let evidence = match (lemma, verb.lower.as_str()) {
        ("want", "leave" | "return") => adjunct::timing(&ts[index + 3..]),
        ("plan", "return") => prep.lower == "to" && prep.has("IN") && adjunct::destination(tail),
        _ => false,
    };
    if !evidence {
        return false;
    }
    let prefix = &ts[index.saturating_sub(7)..=index];
    !prefix.iter().any(|t| t.raw == "HR")
        && !prefix.iter().flat_map(|t| &t.readings).any(|r| {
            matches!(
                r.lemma.as_str(),
                "work"
                    | "job"
                    | "staff"
                    | "employee"
                    | "employer"
                    | "worker"
                    | "manager"
                    | "supervisor"
                    | "commander"
                    | "boss"
                    | "company"
                    | "office"
                    | "shift"
                    | "duty"
                    | "soldier"
                    | "officer"
                    | "army"
                    | "military"
                    | "permission"
                    | "approval"
                    | "absence"
                    | "request"
                    | "vacation"
                    | "holiday"
            )
        })
}

pub(super) fn check(text: &str, ts: &[Token], out: &mut Vec<Finding>) {
    past_question(ts, out);
    for (index, window) in ts.windows(4).enumerate() {
        let [s, control, verb, object] = window else {
            unreachable!()
        };
        if !verb.raw.starts_with(char::is_lowercase)
            || !exact(verb, "VB")
            || verb.has("IN")
            || verb.has("MD")
            || &text[control.end..verb.start] != " "
            || &text[verb.end..object.start] != " "
        {
            continue;
        }
        let hint = control.readings.iter().find_map(|r| {
            if !matches!(r.pos.as_str(), "VBD" | "VBZ" | "VBP") || !subject_agrees(s, &r.pos) {
                return None;
            }
            if complement(&r.lemma, verb, object, &ts[index + 4..]) {
                return Some("Consider using a to-infinitive after this verb.");
            }
            if motion(&r.lemma, ts, index) {
                return Some(if verb.lower == "leave" {
                    "If you mean departing rather than permission or time off, consider “to leave”."
                } else {
                    "If you mean coming back, consider using “to return”."
                });
            }
            None
        });
        let Some(message) = hint else {
            continue;
        };
        emit(
            out,
            verb,
            "LR_FALLBACK_EN_CONTROL",
            false,
            message,
            format!("to {}", verb.raw),
        );
    }
}
