//! English verb complements. A bare infinitive may also be a noun,
//! so require evidence on both sides of the candidate.
use super::{emit, exact, unique, Finding, Replacement, Token};

fn subject_agrees(subject: &Token, tag: &str) -> bool {
    if subject.has("PRP_S") {
        return true;
    }
    let plural = exact(subject, "NNS") || exact(subject, "NNPS");
    // NN:UN includes count nouns with a mass sense ("a guard" vs
    // "on guard"). Only admit that reading at the head of a singular NP.
    let singular = exact(subject, "NN")
        || exact(subject, "NNP")
        || exact(subject, "NN:UN") && subject.chunks.contains(&"E-NP-singular");
    plural != singular
        && match tag {
            "VBD" => true,
            "VBP" => plural,
            "VBZ" => singular,
            _ => false,
        }
}

fn complement(lemma: &str, verb: &Token, object: &Token, next: Option<&Token>) -> bool {
    // A preposition alone is not evidence: "plan work on ...", "plan
    // travel to ..." and "offer help to ..." can have nominal objects.
    if matches!(
        object.lower.as_str(),
        "in" | "at" | "on" | "near" | "outside" | "inside"
    ) {
        // Stative predicates take a location rather than a destination.
        // A complete locative complement is stronger evidence than a
        // following particle alone. Avoid "plan work in" and "plan travel in".
        return matches!(lemma, "intend" | "decide" | "agree" | "promise" | "refuse")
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
    if did.lower != "did" || !subject.has("PRP_S") {
        return;
    }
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
    } else if question.len() != ts.len() || predicate.len() != rest.len() {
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

// A bare motion verb can also be a noun after "want". A closed
// time-of-day phrase suggests a departure or return. A date, duration,
// purpose clause, or a work/permission context is not enough evidence.
fn timed_motion(ts: &[Token], index: usize) -> bool {
    let [_, _, motion, prep, time, rest @ ..] = &ts[index..] else {
        return false;
    };
    if !motion.has("NN")
        || !matches!(motion.lower.as_str(), "leave" | "return")
        || !prep.has("IN")
        || !matches!(prep.lower.as_str(), "before" | "after" | "at")
        || !time.has("NN")
        || !matches!(
            time.lower.as_str(),
            "dawn"
                | "daybreak"
                | "sunrise"
                | "sunup"
                | "sunset"
                | "sundown"
                | "dusk"
                | "nightfall"
                | "dark"
        )
        || rest
            .first()
            .is_some_and(|t| !matches!(t.raw, "." | "!" | "?" | "…" | "”" | "\""))
    {
        return false;
    }
    !ts[..=index]
        .iter()
        .rev()
        .take(8)
        .flat_map(|t| &t.readings)
        .any(|r| {
            matches!(
                r.lemma.as_str(),
                "work"
                    | "job"
                    | "staff"
                    | "employee"
                    | "employer"
                    | "worker"
                    | "manager"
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
            if complement(&r.lemma, verb, object, ts.get(index + 4)) {
                return Some("Consider using a to-infinitive after this verb.");
            }
            if r.lemma == "want" && timed_motion(ts, index) {
                return Some(if verb.lower == "leave" {
                    "If you mean departing rather than permission or time off, consider “to leave”."
                } else {
                    "If you mean coming back, consider using a to-infinitive after “want”."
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
