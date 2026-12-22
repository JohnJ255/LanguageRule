//! Bounded complements of motion verbs. Accept a whole phrase, not a
//! prefix: "after the show" is useful evidence, "after the show ended"
//! and "after the show to see a doctor" need a different analysis.
use super::Token;

const PLACES: &[&str] = &[
    "harbor", "harbour", "port", "marina", "pier", "dock", "shore", "coast", "island", "mainland",
    "ship", "boat", "camp", "cabin", "village", "town", "city", "hotel", "inn", "house", "station",
    "airport",
];
const WEATHER: &[&str] = &[
    "rain",
    "snow",
    "storm",
    "thunderstorm",
    "downpour",
    "blizzard",
    "hurricane",
    "tornado",
    "flood",
    "fog",
];
const OCCASIONS: &[&str] = &[
    "meeting",
    "conference",
    "lecture",
    "seminar",
    "debate",
    "ceremony",
    "festival",
    "concert",
    "recital",
    "performance",
    "rehearsal",
    "screening",
    "show",
    "parade",
    "reception",
    "play",
    "musical",
    "opera",
    "ballet",
    "premiere",
    "matinee",
    "exhibition",
    "intermission",
    "act",
];
const DAY_TIMES: &[&str] = &[
    "dawn",
    "daybreak",
    "sunrise",
    "sunup",
    "sunset",
    "sundown",
    "dusk",
    "nightfall",
    "dark",
    "midnight",
    "noon",
    "midday",
    "breakfast",
    "brunch",
    "lunch",
    "dinner",
    "supper",
];

fn whole(tail: &[Token], accept: impl FnOnce(&[Token]) -> bool) -> bool {
    // The caller already split by sentence. A closing quote can also
    // precede a speech tag within one sentence. Don't cross a plain comma.
    const MAX: usize = 16;
    let end = tail
        .iter()
        .take(MAX + 1)
        .enumerate()
        .find_map(|(i, t)| {
            let stop = matches!(t.raw, "." | "!" | "?" | "…" | "”" | "\"")
                || t.raw == ","
                    && tail
                        .get(i + 1)
                        .is_some_and(|next| matches!(next.raw, "”" | "\""));
            stop.then_some(i)
        })
        .unwrap_or(tail.len());
    end <= MAX && accept(&tail[..end])
}

fn noun_in(t: &Token, class: &[&str]) -> bool {
    t.readings
        .iter()
        .any(|r| r.pos.starts_with("NN") && class.contains(&r.lemma.as_str()))
}

fn modifier(t: &Token) -> bool {
    (t.has("JJ") || t.has("NN")) && !t.has("IN") && !t.has("PRP")
}

fn event(ts: &[Token]) -> bool {
    let [article, modifiers @ .., head] = ts else {
        return false;
    };
    if !article.has("DT")
        || !matches!(article.lower.as_str(), "a" | "an" | "the")
        || modifiers.len() > 2
        || !modifiers.iter().all(modifier)
    {
        return false;
    }
    // An indefinite gathering or an employment/family occasion can
    // instead be the reason for requesting leave.
    noun_in(head, WEATHER)
        || article.lower == "the"
            && noun_in(head, OCCASIONS)
            && !modifiers.iter().any(|t| {
                matches!(
                    t.lower.as_str(),
                    "board"
                        | "staff"
                        | "business"
                        | "work"
                        | "union"
                        | "team"
                        | "medical"
                        | "family"
                        | "department"
                        | "office"
                        | "company"
                        | "school"
                        | "parent"
                )
            })
}

fn time_of_day(t: &Token) -> bool {
    t.has("NN") && DAY_TIMES.contains(&t.lower.as_str())
}

fn anchor(ts: &[Token]) -> bool {
    match ts {
        [time] => time_of_day(time),
        [article, phase, of, activity @ ..]
            if article.lower == "the"
                && matches!(phase.lower.as_str(), "beginning" | "start" | "end")
                && of.lower == "of" =>
        {
            event(activity)
        }
        _ => event(ts),
    }
}

// Dates and deadlines are only corroboration after a particle or an
// object. After "want leave" they can describe a request for time off.
fn schedule(ts: &[Token]) -> bool {
    match ts {
        [prep, duration @ ..]
            if prep.has("IN") && matches!(prep.lower.as_str(), "after" | "in") =>
        {
            let units = &["second", "minute", "hour", "day", "week"];
            match duration {
                [amount, unit] => {
                    (amount.has("CD") || matches!(amount.lower.as_str(), "a" | "an" | "one"))
                        && noun_in(unit, units)
                }
                [a, few, unit] => a.lower == "a" && few.lower == "few" && noun_in(unit, units),
                _ => false,
            }
        }
        [day] => matches!(day.lower.as_str(), "today" | "tonight" | "tomorrow"),
        [day, part] if matches!(day.lower.as_str(), "this" | "tomorrow") => {
            matches!(part.lower.as_str(), "morning" | "afternoon" | "evening")
        }
        [prep, object @ ..] if prep.has("IN") && matches!(prep.lower.as_str(), "until" | "by") => {
            anchor(object)
        }
        _ => false,
    }
}

fn temporal(ts: &[Token]) -> bool {
    let ts = match ts {
        [adv, rest @ ..]
            if adv.has("RB")
                && matches!(
                    adv.lower.as_str(),
                    "just" | "shortly" | "immediately" | "right" | "well" | "long" | "soon"
                ) =>
        {
            rest
        }
        _ => ts,
    };
    let [prep, object @ ..] = ts else {
        return false;
    };
    if !prep.has("IN") {
        return false;
    }
    match prep.lower.as_str() {
        "as" => matches!(
            object,
            [adv, as_, possible]
                if adv.has("RB") && matches!(adv.lower.as_str(), "soon" | "early" | "late" | "quickly")
                    && as_.lower == "as" && possible.lower == "possible"
        ),
        "at" => matches!(object, [time] if time_of_day(time)),
        "before" | "after" => {
            anchor(object)
                || match object {
                    [activity @ .., day] if matches!(day.lower.as_str(), "today" | "tonight") => {
                        event(activity)
                    }
                    [activity @ .., at, time] if at.lower == "at" => {
                        event(activity) && time_of_day(time)
                    }
                    [activity @ .., this, part]
                        if this.lower == "this"
                            && matches!(
                                part.lower.as_str(),
                                "morning" | "afternoon" | "evening"
                            ) =>
                    {
                        event(activity)
                    }
                    _ => false,
                }
        }
        _ => false,
    }
}

pub(super) fn timing(ts: &[Token]) -> bool {
    whole(ts, temporal)
}

// Try only bounded NP heads. A second adjunct may follow a destination
// ("the old village just after sunrise"), but never an arbitrary clause.
fn object_then_time(ts: &[Token], object: impl Fn(&[Token]) -> bool) -> bool {
    (1..=ts.len().min(4)).any(|n| {
        let (np, tail) = ts.split_at(n);
        object(np) && (tail.is_empty() || temporal(tail) || schedule(tail))
    })
}

pub(super) fn destination(ts: &[Token]) -> bool {
    whole(ts, |body| {
        object_then_time(body, |np| {
            let [article, modifiers @ .., place] = np else {
                return false;
            };
            article.has("DT")
                && matches!(article.lower.as_str(), "a" | "an" | "the")
                && modifiers.iter().all(modifier)
                && noun_in(place, PLACES)
        })
    })
}

pub(super) fn modified_companion(ts: &[Token]) -> bool {
    whole(ts, |body| {
        object_then_time(body, |np| {
            let [_, modifiers @ .., head] = np else {
                return false;
            };
            modifiers.iter().all(|t| t.has("CD") || modifier(t)) && head.has("NN")
        })
    })
}

pub(super) fn after_particle(ts: &[Token]) -> bool {
    whole(ts, |body| {
        if body.is_empty() || temporal(body) || schedule(body) {
            return true;
        }
        match body {
            // An interval modifying a time boundary is evidence after
            // a particle, not after "want leave" (a possible duration).
            [a, few, unit, rest @ ..]
                if a.lower == "a" && few.lower == "few" && noun_in(unit, &["minute", "hour"]) =>
            {
                temporal(rest)
            }
            [count, unit, rest @ ..] if count.has("CD") && noun_in(unit, &["minute", "hour"]) => {
                temporal(rest)
            }
            [prep, target @ ..]
                if prep.has("IN")
                    && matches!(
                        prep.lower.as_str(),
                        "to" | "towards" | "toward" | "from" | "at"
                    ) =>
            {
                object_then_time(target, |np| match np {
                    [head] => head.has("NN") || head.has("PRP_O"),
                    [first, modifiers @ .., head] => {
                        (first.has("DT") || first.has("PRP$") || modifier(first))
                            && modifiers.iter().all(modifier)
                            && head.has("NN")
                    }
                    _ => false,
                })
            }
            _ => false,
        }
    })
}
