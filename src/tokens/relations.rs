//! Local relations that require both a governor and a following
//! predicate. Never change the dictionary, token boundaries or offsets.
use super::Token;

fn finite(t: &Token) -> bool {
    t.has("MD") || t.has("VBP") || t.has("VBZ") || t.has("VBD")
}

// A finite predicate after a complete noun phrase can show that an
// apparent plural is a modifier, not the head ("a systems check is ...").
// Do not infer this from an ambiguous bare verb alone ("a dogs bark").
pub(super) fn nominal_head(ts: &[Token], start: usize) -> Option<usize> {
    let [det, item, word, rest @ ..] = &ts[start..] else {
        return None;
    };
    if item.first || word.first {
        return None;
    }
    if det.lower == "no" && (item.has("JJ") || item.has("VBN")) {
        if word.has("NNS") {
            return Some(start + 2);
        }
        if (word.has("JJ") || word.has("VBG"))
            && rest
                .first()
                .is_some_and(|head| !head.first && head.has("NNS"))
        {
            return Some(start + 3);
        }
    }
    if !item.has("NN") {
        return None;
    }
    // In existential clauses a singular classifier can modify the
    // counted plural ("no park benches"). Do not read a finite verb
    // with an object as a plural head ("no child reads this").
    if det.lower == "no"
        && matches!(&ts[..start], [..,there,be] if there.lower=="there" && matches!(be.lower.as_str(),"are"|"were"))
    {
        if word.has("NNS")
            && (!finite(word)
                || rest
                    .first()
                    .is_some_and(|t| t.has("PCT") || t.has("IN") || t.has("RB")))
        {
            return Some(start + 2);
        }
        // A locative complement closes the noun group. An intervening
        // noun/verb homograph is its head, not a verb predicated of "no".
        if (word.has("PCT") || word.has("IN")) && item.has("VB") && !item.has("IN") {
            return Some(start + 1);
        }
    }
    if det.has("CD")
        && item.readings.iter().any(|r| {
            r.pos == "NN"
                && matches!(
                    r.lemma.as_str(),
                    "millimeter"
                        | "centimeter"
                        | "meter"
                        | "kilometer"
                        | "millimetre"
                        | "centimetre"
                        | "metre"
                        | "kilometre"
                        | "inch"
                        | "foot"
                        | "yard"
                        | "mile"
                        | "liter"
                        | "litre"
                        | "gram"
                        | "kilogram"
                        | "pound"
                        | "ounce"
                )
        })
        && word.has("NN")
        && !word.has("NNS")
        && !word.has("IN")
        && rest.first().is_some_and(|v| !v.first && v.has("VBZ"))
    {
        return Some(start + 2);
    }
    if !matches!(det.lower.as_str(), "a" | "an") {
        return None;
    }
    if item.has("NNS")
        && !item.has("NNP")
        && word.has("VBP")
        && word.has("NN")
        && !word.has("NNS")
        && (rest.first().is_some_and(|v| !v.first && v.has("VBZ"))
            || matches!(rest, [link, sub, v, ..] if !link.first && !sub.first && !v.first
                && matches!(link.lower.as_str(), "that" | "which")
                && sub.has("PRP_S") && finite(v)))
    {
        return Some(start + 2);
    }
    if item.has("NNS") {
        return None;
    }
    // Nouns licensing a finite content clause without "that". Require
    // its own plural subject and verb, not merely two adjacent nouns.
    if matches!(
        item.lower.as_str(),
        "feeling"
            | "fear"
            | "hope"
            | "belief"
            | "sense"
            | "suspicion"
            | "hunch"
            | "worry"
            | "concern"
            | "rumor"
            | "rumour"
            | "chance"
    ) && word.has("JJ")
        && matches!(rest, [plural, verb, ..] if !plural.first && !verb.first
            && plural.has("NNS") && (verb.has("MD") || verb.has("VBD") || verb.has("VBP")))
    {
        return Some(start + 1);
    }
    // A conjunction or active past predicate followed by a plural
    // object cannot be an adjective inside the preceding article's NP.
    if matches!(rest, [plural, ..] if !plural.first && plural.has("NNS"))
        && (word.lower == "so" && word.has("CC")
            || word.has("VBD")
                && !word.has("NN")
                && word.readings.iter().any(|r| {
                    matches!(
                        r.lemma.as_str(),
                        "decide"
                            | "resolve"
                            | "discuss"
                            | "raise"
                            | "answer"
                            | "address"
                            | "consider"
                            | "examine"
                            | "review"
                            | "announce"
                            | "report"
                    )
                }))
    {
        return Some(start + 1);
    }
    None
}

// A letter labels the preceding noun, not the next vowel sound.
// An uppercase A on its own remains eligible for article correction.
pub(crate) fn letter_label(ts: &[Token], i: usize) -> bool {
    let t = &ts[i];
    if t.raw != "A" || t.first || t.last || !t.space {
        return false;
    }
    let Some(noun) = i.checked_sub(1).map(|j| &ts[j]) else {
        return false;
    };
    let Some(verb) = ts.get(i + 1) else {
        return false;
    };
    noun.has("NN")
        && matches!(
            noun.lower.as_str(),
            "company"
                | "team"
                | "group"
                | "class"
                | "patient"
                | "subject"
                | "candidate"
                | "person"
                | "student"
                | "party"
                | "country"
                | "city"
                | "point"
                | "route"
                | "line"
                | "road"
                | "building"
                | "gate"
                | "room"
                | "block"
                | "part"
                | "section"
                | "appendix"
                | "table"
                | "figure"
                | "example"
                | "case"
                | "grade"
                | "level"
                | "category"
                | "model"
                | "type"
                | "version"
                | "sample"
                | "solution"
                | "option"
                | "plan"
                | "method"
                | "item"
                | "vitamin"
        )
        && verb.space
        && verb.raw == verb.lower
        && (verb
            .original_readings()
            .iter()
            .any(|r| matches!(r.pos.as_str(), "VBZ" | "VBD"))
            || matches!(verb.lower.as_str(), "over" | "and" | "or" | "against")
                && matches!(&ts[i+2..], [other, letter, ..] if !other.first && !letter.first
                    && other.lower == noun.lower && letter.raw.len() == 1
                    && letter.raw.as_bytes()[0].is_ascii_uppercase()))
}

// In questions, a name can be an attributive modifier ("NASA test
// reports") or part of a joint possessor ("Alex's and Jane's plans").
// A following *plural* head is essential: "Have Mary bought ...?" and
// "How are DNA test equipment ...?" remain subject to agreement checks.
fn plural_subject(right: &[Token]) -> bool {
    let [name, tail @ ..] = right else {
        return false;
    };
    if !name.has("NNP") {
        return false;
    }
    let possessive = |t: &Token| matches!(t.lower.as_str(), "'" | "’" | "'s");
    let modifiers = if let [mark, conj, owners @ ..] = tail {
        if possessive(mark) && conj.lower == "and" {
            let Some(i) = owners.iter().take(4).position(possessive) else {
                return false;
            };
            if i == 0 || !owners[i - 1].has("NN") {
                return false;
            }
            &owners[i + 1..]
        } else {
            tail
        }
    } else {
        tail
    };
    if modifiers.len() == tail.len() && !name.raw.bytes().all(|c| c.is_ascii_uppercase()) {
        return false;
    }
    for item in modifiers.iter().take(4) {
        if item.has("NNS") {
            return true;
        }
        if item.has("VBD") || item.has("VBN") || !(item.has("NN") || item.has("JJ")) {
            break;
        }
    }
    false
}

// Some dependencies cross the XML marker and cannot be represented
// by deleting readings: both occurrences of the verb really are verbs.
pub(crate) fn unrelated_predicate(
    id: &str,
    ts: &[Token],
    i: usize,
    start: usize,
    end: usize,
) -> bool {
    let word = &ts[i];
    if matches!(id, "HE_VERB_AGR" | "WH_AUX_PROPER_NOUN_AGR")
        && end > i
        && matches!(word.lower.as_str(), "are" | "have")
    {
        let suffix = &ts[i + 1..];
        let size = suffix
            .iter()
            .take(12)
            .take_while(|t| !t.raw.is_empty())
            .count();
        return plural_subject(&suffix[..size]);
    }
    if id != "HAVE_PART_AGREEMENT"
        || start + 1 != i
        || end != i
        || !matches!(ts[start].lower.as_str(), "have" | "has" | "had")
        || !finite(word)
    {
        return false;
    }
    // "The chances they had went to ..." vs. "They had went to ...".
    // Require an antecedent and a separate subject of lexical have.
    let left = &ts[start.saturating_sub(7)..start];
    let left = &left[left
        .iter()
        .rposition(|t| t.raw.is_empty())
        .map_or(0, |p| p + 1)..];
    let copula = matches!(word.lower.as_str(), "was" | "were" | "is" | "are");
    if let [.., head, subject] = left {
        // A complementizer by itself ("I know that he had ...")
        // is not an antecedent. Nor is a temporal adjunct ("Yesterday
        // he had ..."). Look for an overtly determined noun phrase.
        let nominal =
            head.has("NN") && matches!(left,[..,det,_,_] if det.has("DT") || det.has("PRP$"));
        let relative = copula
            && matches!(left,[..,antecedent,link,_]
            if (antecedent.has("NNS") || matches!(antecedent.lower.as_str(),"all"|"everything"|"nothing"|"something"))
                && matches!(link.lower.as_str(),"that"|"which"|"who"|"'s"));
        if subject.has("PRP_S")
            && (nominal || relative)
            && (copula || ts.get(i + 1).is_some_and(|n| n.lower == "to" && !n.first))
        {
            return true;
        }
    }
    copula
        && (1..left.len()).any(|k| {
            left[k - 1].has("NNS")
                && left[k].lower == "the"
                && (2..=4).contains(&(left.len() - k))
                && left.last().is_some_and(|t| t.has("NN"))
                && left[k + 1..]
                    .iter()
                    .all(|t| t.has("NN") || t.has("VBN") || t.has("JJ"))
        })
}

fn plural_complement(left: &[Token], right: &[Token]) -> bool {
    let left = match left {
        [prefix @ .., adverb] if adverb.has("RB") => prefix,
        _ => left,
    };
    let [.., subject, copula] = left else {
        return false;
    };
    if !matches!(copula.lower.as_str(), "is" | "'s")
        || !matches!(subject.lower.as_str(), "it" | "he" | "she" | "that")
    {
        return false;
    }
    matches!(right,[prep,det,..] if matches!(prep.lower.as_str(),"under"|"on"|"in"|"over") && det.has("PRP$"))
        || subject.lower == "it"
            && (matches!(right,[cc,other,..] if cc.has("CC") && other.has("NNS"))
                || matches!(right,[link,pred,..] if matches!(link.lower.as_str(),"that"|"who"|"which") && pred.lower=="are")
                || matches!(right,[to,name,mark,..] if to.lower=="to" && name.has("NNP") && mark.lower=="'s"))
}

pub(super) fn disambiguate(tokens: &mut [Token]) {
    for sentence in tokens.split_inclusive_mut(|t| t.last) {
        for i in 1..sentence.len() {
            let (left, tail) = sentence.split_at_mut(i);
            let (word, right) = tail.split_first_mut().unwrap();
            let left: &[Token] = left;
            let subject = &left[i - 1];
            if word.has("NNS") && word.has("VBZ") && plural_complement(left, right) {
                word.prefer(|p| p == "NNS");
            } else if subject.lower == "your"
                && word.has("VBG")
                && word.has("NN")
                && (matches!(left,[..,conj,_] if conj.has("CC") && right.first().is_some_and(|t| t.lower=="with"))
                    || right.first().is_some_and(|t| t.raw == "?")
                        && left
                            .iter()
                            .rev()
                            .skip(1)
                            .take(2)
                            .any(|t| matches!(t.lower.as_str(), "this" | "that")))
            {
                word.prefer(|p| p.starts_with("NN"));
            // Floating quantifiers in "they all travel": the mass noun
            // sense (as in "give my all") cannot occupy the adverb slot.
            } else if word.lower == "all"
                && subject.has("PRP_S")
                && matches!(subject.lower.as_str(), "they" | "we" | "you")
                && right
                    .first()
                    .is_some_and(|v| v.has("MD") || v.has("VBP") || v.has("VBD"))
            {
                // Retain the pronominal reading: the quantifier still
                // closes its own group after the subject.
                word.prefer(|p| matches!(p, "PDT" | "DT" | "PRP"));
            } else if matches!(subject.lower.as_str(), "many" | "few" | "several")
                && (subject.first
                    || matches!(left, [.., link, _] if matches!(link.lower.as_str(),"though"|"although"|"but"|"while")))
                && word.has("VBP")
                && word.has("NN")
                && (matches!(right, [link, subject, verb, ..] if link.lower == "that"
                    && (subject.has("PRP_S") || subject.has("NNS")) && finite(verb))
                    || matches!(right, [link, det, subject, verb, ..] if link.lower=="that"
                        && det.has("DT") && subject.has("NN") && finite(verb)))
            {
                // A quantifier can be a subject; a separate finite
                // clause distinguishes "many say that ..." from
                // "many claim forms". Only at clause onset: after
                // "there are", a that-clause may modify a noun.
                word.prefer(|p| p == "VBP");
            }
        }
    }
}
