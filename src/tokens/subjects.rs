//! Choose the head of a counted existential subject before building chunks.
//! Work on one short phrase: neither a sentence nor an arbitrary skip can
//! be consumed while looking for an adjective or a complement.
use super::Token;

fn countable_plural(t: &Token) -> bool {
    // Quantities taken as a whole can license singular agreement.
    t.has("NNS")
        && !t.readings.iter().any(|r| {
            matches!(
                r.lemma.as_str(),
                "mile"
                    | "meter"
                    | "metre"
                    | "kilometre"
                    | "kilometer"
                    | "foot"
                    | "inch"
                    | "yard"
                    | "minute"
                    | "hour"
                    | "second"
                    | "day"
                    | "week"
                    | "month"
                    | "year"
                    | "dollar"
                    | "pound"
                    | "euro"
                    | "percent"
                    | "kilo"
                    | "kilogram"
                    | "ton"
                    | "liter"
                    | "litre"
            )
        })
}

fn quantity(t: &Token) -> bool {
    t.has("CD")
        && (t.raw.parse::<u32>().is_ok_and(|number| number > 1)
            || matches!(
                t.lower.as_str(),
                "two"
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
                    | "thirteen"
                    | "fourteen"
                    | "fifteen"
                    | "sixteen"
                    | "seventeen"
                    | "eighteen"
                    | "nineteen"
                    | "twenty"
            ))
}

fn modifier(t: &Token) -> bool {
    !t.has("NNS") && !t.has("CD") && (t.has("JJ") || t.has("VBG")) && !t.has("IN")
}

fn complement(tail: &mut [Token]) {
    let Some((first, rest)) = tail.split_first_mut() else {
        return;
    };
    if first.first {
        return;
    }
    let next = rest.first().filter(|_| !first.last);
    // "left" can mean a direction (noun) or remaining (participle).
    // Do not absorb a postpositive participle or "in the room" into the
    // preceding NP, even if the dictionary also knows a noun reading.
    if first.lower == "left"
        && first.has("VBN")
        && next.is_none_or(|n| n.has("PCT") || n.has("IN") || n.has("TO") || n.has("RB"))
    {
        first.prefer(|tag| tag == "VBN");
    } else if first.has("VBG") && next.is_some_and(|n| n.has("IN")) {
        first.prefer(|tag| tag == "VBG");
    } else if first.has("IN")
        && matches!(
            first.lower.as_str(),
            "in" | "by" | "under" | "over" | "outside" | "inside" | "behind"
        )
        && next.is_some_and(|n| n.has("DT") || n.has("PRP$") || n.has("NN"))
    {
        first.prefer(|tag| tag == "IN");
    }
}

fn uncounted(intro: &Token, determiner: &mut Token, rest: &mut [Token]) {
    let [modifier, head, tail @ ..] = rest else {
        return;
    };
    if modifier.last || !(modifier.has("NNS") || modifier.has("NNPS")) {
        return;
    }
    // "The trouble here is that prices are high": the clause has a
    // predicate, and "that" does not determine the following plural.
    if intro.lower == "here"
        && !intro.first
        && determiner.lower == "that"
        && (head.has("VBP") || head.has("VBD") || head.has("MD"))
    {
        determiner.prefer(|tag| matches!(tag, "WDT" | "WP"));
        return;
    }
    // In "a sports bar", the ambiguous noun/verb after "sports"
    // heads a singular compound. Require an actual nominal reading and
    // an NP boundary, not a preposition ("the students in the room").
    if matches!(
        determiner.lower.as_str(),
        "a" | "an" | "another" | "the" | "no" | "any"
    ) && head.has("VBP")
        && !head.has("IN")
        && !head.has("NNS")
        && head
            .readings
            .iter()
            .any(|r| matches!(r.pos.as_str(), "NN" | "NN:UN" | "NN:U"))
        && (head.last
            || tail
                .first()
                .is_some_and(|t| t.has("IN") || t.has("PCT") || t.has("CC")))
    {
        head.prefer(|tag| tag.starts_with("NN"));
        if !head.last {
            complement(tail);
        }
    }
}

// In a negative modal question the subject can itself look like a
// lexical verb. Look past one prepositional modifier for the actual
// bare infinitive. Do not reinterpret "We won't work on your plan."
pub(super) fn negative_inversion(left: &[Token], word: &Token, right: &[Token]) -> bool {
    let [prefix @ .., modal, not] = left else {
        return false;
    };
    if word.first
        || not.first
        || !modal.has("MD")
        || !(modal.first || prefix.last().is_some_and(|t| t.has("CC") || t.raw == ","))
        || !matches!(not.lower.as_str(), "not" | "n't")
        || !word.has("NN:U")
        || !word.has("VBP")
    {
        return false;
    }
    matches!(right, [prep, det, noun, verb, ..]
        if !prep.first && !det.first && !noun.first && !verb.first
        && matches!(prep.lower.as_str(),"of" | "on" | "in" | "from")
        && (det.has("DT") || det.has("PRP$")) && noun.has("NN")
        && verb.readings.iter().any(|r|r.pos=="VB"))
}

// "In a busy city teachers carry chalk": city is also an adjective,
// but the unambiguous plural and its present-tense predicate start a
// new clause. Do not infer this boundary from a plural alone.
pub(super) fn opening_location(tokens: &[Token]) -> bool {
    let [prep, article, adjective, place, subject, verb, ..] = tokens else {
        return false;
    };
    prep.first
        && matches!(prep.lower.as_str(), "in" | "at" | "on")
        && prep.has("IN")
        && !tokens[1..6].iter().any(|t| t.first)
        && matches!(article.lower.as_str(), "a" | "an")
        && adjective.has("JJ")
        && place.original_readings().iter().any(|r| r.pos == "JJ")
        && place
            .readings
            .iter()
            .any(|r| matches!(r.pos.as_str(), "NN" | "NN:UN"))
        && subject.has("NNS")
        && subject.readings.iter().all(|r| r.pos == "NNS")
        && verb.has("VBP")
        && !verb.has("MD")
}

pub(super) fn disambiguate(tokens: &mut [Token]) {
    for i in 0..tokens.len() {
        if opening_location(&tokens[i..]) {
            tokens[i + 3].prefer(|tag| matches!(tag, "NN" | "NN:UN"));
            tokens[i + 5].prefer(|tag| tag == "VBP");
        }
        let [intro, copula, count, tail @ ..] = &mut tokens[i..] else {
            break;
        };
        if !matches!(intro.lower.as_str(), "there" | "here")
            || intro.last
            || copula.last
            || count.last
            || !matches!(copula.lower.as_str(), "is" | "are" | "was" | "were" | "'s")
        {
            continue;
        }
        let cardinal = quantity(count);
        if !cardinal
            && !matches!(
                count.lower.as_str(),
                "many" | "several" | "numerous" | "few"
            )
        {
            uncounted(intro, count, tail);
            continue;
        }
        if intro.lower == "here" && !intro.first {
            continue;
        }
        let offset = match tail {
            [noun, ..] if countable_plural(noun) => 0,
            [adj, noun, ..] if !adj.last && modifier(adj) && countable_plural(noun) => 1,
            _ => continue,
        };
        // "three" can itself be a noun and "green" can denote a colour.
        // Prefer their modifier readings only after confirming a real head.
        if cardinal {
            count.prefer(|tag| tag == "CD");
        }
        if offset == 1 {
            tail[0].prefer(|tag| tag.starts_with("JJ") || tag == "VBG");
        }
        if !tail[offset].last {
            complement(&mut tail[offset + 1..]);
        }
    }
}
