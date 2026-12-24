//! Small English clause frames. A possible verb reading alone does not
//! establish a predicate: require a separate subject or complement.
use super::{Reading, Token};

fn bare(t: &Token) -> bool {
    t.readings.iter().any(|r| r.pos == "VB")
}

// "Let's [not] leave" has an object clitic (us), not a genitive
// or a form of have. Keep the original readings for raw XML predicates.
pub(super) fn hortative(tail: &mut [Token]) -> bool {
    let [suffix, rest @ ..] = tail else {
        return false;
    };
    if suffix.space || suffix.lower != "'s" {
        return false;
    }
    let n = rest
        .iter()
        .take(2)
        .take_while(|w| {
            !w.first
                && matches!(
                    w.lower.as_str(),
                    "all" | "not" | "just" | "also" | "never" | "each"
                )
        })
        .count();
    // "Let's all three of us go" contains a partitive subject, not
    // the object of a singular verb. Do not treat "let's all pupils
    // go" the same way; that may be a genuine error for "lets".
    let n = if matches!(&rest[n..],[count,prep,us,..] if count.has("CD")
        && prep.lower=="of" && us.lower=="us" && !us.first)
    {
        n + 3
    } else {
        n
    };
    if !rest.get(n).is_some_and(|v| !v.first && v.space && bare(v)) {
        return false;
    }
    suffix.set_readings(vec![Reading {
        lemma: "we".into(),
        pos: "PRP_O1P".into(),
    }]);
    if n == 1 && rest[0].lower == "each" {
        // Floating quantifier, not the determiner of a nominal object.
        rest[0].set_readings(vec![Reading {
            lemma: "each".into(),
            pos: "RB".into(),
        }]);
    }
    true
}

// "We parents sometimes disagree", but not "We likes fish". The
// noun apposition must be followed by an independent plural predicate.
pub(super) fn apposition(prev: Option<&Token>, t: &Token, right: &[Token]) -> bool {
    if !t.has("NNS") || !prev.is_some_and(|p| p.lower == "we" || p.first && p.lower == "you") {
        return false;
    }
    let adv = right
        .first()
        .is_some_and(|w| !w.first && w.has("RB") && !w.has("NN"));
    right
        .get(usize::from(adv))
        .is_some_and(|v| !v.first && v.has("VBP") && (adv || !v.has("NN") || v.lower == "have"))
}

// A complete relative clause licenses a nominal object of possessive
// have. A demonstrative alone ("I have write that note") does not.
fn relative(tail: &[Token]) -> bool {
    let Some((link, rest)) = tail.split_first() else {
        return false;
    };
    if !matches!(link.lower.as_str(), "that" | "which" | "who") {
        return false;
    }
    let subject = rest.first().is_some_and(|p| p.has("PRP_S"));
    let rest = &rest[usize::from(subject)..];
    let adv = rest.first().is_some_and(|w| w.has("RB") && !w.has("VB"));
    let Some(v) = rest.get(usize::from(adv)) else {
        return false;
    };
    v.has("MD") || (v.has("VBZ") || v.has("VBP") || v.has("VBD")) && (subject || !v.has("NN"))
}

fn auxiliary(t: &Token) -> bool {
    t.has("MD") || matches!(t.lower.as_str(), "do" | "does" | "did")
}

pub(super) fn disambiguate(tokens: &mut [Token]) {
    for sentence in tokens.split_inclusive_mut(|t| t.last) {
        for i in 0..sentence.len() {
            let (left, tail) = sentence.split_at_mut(i);
            let (t, right) = tail.split_first_mut().unwrap();
            if t.first && t.has("WRB") && right.first().is_some_and(auxiliary) {
                // Interrogative, not the subject noun sense of "why".
                t.prefer(|tag| tag == "WRB");
            }
            if t.has("NN")
                && t.has("VB")
                && !t.has("VBN")
                && matches!(left, [.., subject, have] if subject.has("PRP_S")
                    && matches!(have.lower.as_str(), "have" | "has" | "had"))
                && relative(right)
            {
                t.prefer(|tag| tag.starts_with("NN"));
            }
            let [intro, rest @ ..] = right else {
                continue;
            };
            if !auxiliary(t) || !(t.first || left.last().is_some_and(|wh| wh.has("WRB"))) {
                continue;
            }
            // An inverted auxiliary and a later bare infinitive can
            // enclose a plural subject, not a third-person singular verb.
            if let [noun, verb, tail @ ..] = rest {
                if matches!(intro.lower.as_str(), "all" | "n't" | "not")
                    && noun.has("NNS")
                    && noun.has("VBZ")
                    && bare(verb)
                    && (!verb.has("NN")
                        || tail.first().is_some_and(|o| o.has("PRP$") || o.has("DT")))
                {
                    noun.prefer(|tag| tag == "NNS");
                }
            }
            if let [adv, verb, ..] = rest {
                if matches!(intro.lower.as_str(), "these" | "those")
                    && adv.has("RB")
                    && !adv.has("NNS")
                    && bare(verb)
                {
                    adv.prefer(|tag| tag == "RB");
                }
            }
        }
    }
}
