//! Refine the number-bearing head of a quantified complement. The ordinary
//! chunker deliberately stops at potential predicates and conjunctions.
use super::Token;

pub(super) fn head(ts: &[Token], start: usize, head: usize) -> usize {
    let [.., measure, of] = &ts[..start] else {
        return head;
    };
    if of.lower != "of"
        || of.first
        || ts[start].first
        || !matches!(
            measure.lower.as_str(),
            "lot"
                | "lots"
                | "number"
                | "couple"
                | "pair"
                | "bunch"
                | "handful"
                | "collection"
                | "group"
                | "plenty"
                | "series"
                | "variety"
        )
    {
        return head;
    }
    // A plural object is complete before a named subject of a contact
    // relative ("projects Alice finished") or a vocative with a comma.
    if let [plural, name, after, ..] = &ts[start..] {
        if head > start
            && plural.has("NNS")
            && plural.raw.starts_with(char::is_lowercase)
            && name.raw.starts_with(char::is_uppercase)
            && !name.first
            && !after.first
            && name.original_readings().iter().any(|r| r.pos == "NNP")
            && (after.raw == "," || after.has("VBD") || after.has("VBZ") || after.has("MD"))
        {
            return start;
        }
    }
    let noun = &ts[head];
    if noun.has("NNS") || !noun.has("NN") || !noun.raw.starts_with(char::is_lowercase) {
        return head;
    }
    match &ts[head + 1..] {
        // The first of two coordinated adjectives also has a common noun
        // sense. A conjunction alone is not evidence to skip a noun.
        [link, adj, plural, ..]
            if noun.original_readings().iter().any(|r| r.pos == "JJ")
                && !link.first
                && matches!(link.lower.as_str(), "and" | "or")
                && !adj.first
                && adj.has("JJ")
                && !plural.first
                && plural.has("NNS") =>
        {
            head + 3
        }
        // Unhyphenated resemblance modifier. A plural before "like"
        // can instead be the subject of a finite verb.
        [like, plural, ..]
            if !like.first
                && like.lower == "like"
                && !plural.first
                && plural.has("NNS")
                && !noun.has("NN:U") =>
        {
            head + 2
        }
        // A mass head can have an unrelated VBP reading. Require the
        // following infinitival complement rather than guessing at a verb.
        [mass, to, verb, ..]
            if !mass.first
                && mass.has("NN:U")
                && mass.has("VBP")
                && !to.first
                && to.lower == "to"
                && !verb.first
                && verb.readings.iter().any(|r| r.pos == "VB") =>
        {
            head + 1
        }
        _ => head,
    }
}
