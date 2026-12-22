//! Prefer a verb phrase only when the governing verb and complement agree.
//! Keep genuine noun readings (e.g. permission, leave, work) available.
use super::Token;

fn governor(control: &Token, prev: Option<&Token>) -> bool {
    let Some(prev) = prev else {
        return false;
    };
    if prev.has("DT") || prev.has("PRP$") || matches!(prev.lower.as_str(), "if" | "let") {
        return false;
    }
    let modal_like = matches!(prev.lower.as_str(), "would" | "'d");
    let subject = prev.has("PRP_S")
        || prev.has("MD")
        || matches!(prev.lower.as_str(), "not" | "n't" | "to")
        || prev.has("NN") && !prev.has("VB") && !prev.has("IN");
    subject
        && control.readings.iter().any(|r| {
            r.pos.starts_with("VB")
                && (matches!(r.lemma.as_str(), "want" | "need" | "try" | "hope")
                    || modal_like && matches!(r.lemma.as_str(), "like" | "love"))
        })
}

fn clear_verb(bare: &Token, next: Option<&Token>) -> bool {
    // Count nouns such as "go" normally take a determiner. A clause
    // boundary or an adverbial gives independent evidence of a predicate.
    match bare.lower.as_str() {
        "be" | "become" | "know" | "understand" | "remember" | "believe" | "learn" | "have" => true,
        "go" | "come" | "sit" | "depart" => next.is_none_or(|t| {
            t.has("PCT") || t.has("CC") || t.has("RB") || t.has("IN") || t.has("TO")
        }),
        "say" | "spend" | "apply" | "install" => next.is_none_or(|t| t.has("PCT") || t.has("CC")),
        "tell" | "thank" => next.is_some_and(|t| t.has("PRP_O") || t.has("WP") || t.has("WRB")),
        "try" => next.is_some_and(|t| t.has("TO") || t.has("RB")),
        _ => false,
    }
}

// With an inverted modal the next word can be its subject ("How would
// hope help me?"). Undo the earlier modal + VB preference only if a
// mass noun reading actually exists and a separate bare predicate follows.
fn inverted_subject(left: &[Token], control: &mut Token) -> bool {
    if !matches!(left, [.., wh, modal] if !modal.first && wh.has("WRB") && modal.has("MD")) {
        return false;
    }
    let Some(original) = &control.original else {
        return false;
    };
    let nouns: Vec<_> = original
        .iter()
        .filter(|r| matches!(r.pos.as_str(), "NN:U" | "NN:UN"))
        .cloned()
        .collect();
    if nouns.is_empty() {
        return false;
    }
    control.readings = nouns;
    true
}

// A contact relative ends before the matrix predicate:
// "The maps [we need] cover the coast." The early object heuristic can
// select VB in front of an article. Recover VBP only with an independent
// plural subject and a predicate that describes the contents of that NP.
fn contact_relative(
    left: &[Token],
    control: &mut Token,
    predicate: &mut Token,
    tail: &[Token],
) -> bool {
    let [prefix @ .., head, pronoun] = left else {
        return false;
    };
    if pronoun.first
        || !pronoun.has("PRP_S")
        || !head.has("NNS")
        || head.first
        || !matches!(
            control.lower.as_str(),
            "need" | "want" | "needs" | "wants" | "needed" | "wanted"
        )
        || !matches!(
            predicate.lower.as_str(),
            "include" | "contain" | "cover" | "list" | "show" | "describe" | "provide" | "require"
        )
        || predicate.last
        || !tail.first().is_some_and(|t| t.has("DT") || t.has("PRP$"))
    {
        return false;
    }
    // A leading PP ("For the slides we need ...") or time adjunct
    // ("These days we need ...") need not supply a subject at all.
    let anchored = prefix
        .iter()
        .rev()
        .take(3)
        .find(|t| t.first || !(t.has("JJ") || t.has("NN")));
    if !anchored.is_some_and(|t| t.first && (t.lower == "the" || t.has("PRP$"))) {
        return false;
    }
    let Some(finite) = predicate
        .original_readings()
        .iter()
        .find(|r| r.pos == "VBP")
        .cloned()
    else {
        return false;
    };
    if predicate.has("VBP") {
        predicate.prefer(|tag| tag == "VBP");
    } else {
        predicate.readings = vec![finite];
    }
    control.prefer(|tag| matches!(tag, "VBP" | "VBZ" | "VBD"));
    true
}

// "log in details" can be a nominal compound, unlike "log in tomorrow"
// or "log in to the portal". Don't force a verb over this reading.
fn nominal_particle(bare: &Token, tail: &[Token]) -> bool {
    let [particle, noun, rest @ ..] = tail else {
        return false;
    };
    if particle.last || !noun.has("NN") || noun.has("RB") || noun.has("IN") || noun.has("DT") {
        return false;
    }
    match (bare.lower.as_str(), particle.lower.as_str()) {
        ("log", "in" | "on" | "off" | "out") | ("set" | "pick", "up") => true,
        // "focus" is also a mass noun. Require stronger evidence before
        // flattening an entire noun compound into a verbal complement.
        ("focus", "on") => {
            !noun.has("JJ") && !noun.last && rest.first().is_some_and(|t| t.has("NN"))
        }
        _ => false,
    }
}

pub(super) fn disambiguate(tokens: &mut [Token]) {
    for i in 0..tokens.len() {
        let (left, rest) = tokens.split_at_mut(i);
        let [control, bare, tail @ ..] = rest else {
            break;
        };
        if control.first
            || control.last
            || !bare.space
            || !bare.raw.starts_with(char::is_lowercase)
            || !bare.readings.iter().any(|r| r.pos == "VB")
            || !governor(control, left.last())
            || inverted_subject(left, control)
            || contact_relative(left, control, bare, tail)
            || !bare.last && nominal_particle(bare, tail)
        {
            continue;
        }
        let next = tail.first_mut().filter(|_| !bare.last);
        let simple = clear_verb(bare, next.as_deref());
        // A particle can itself be a noun, adverb or preposition. Only
        // promote this specific reading when licensed by the preceding verb.
        let particle = next.is_some_and(|p| {
            let tag = match (bare.lower.as_str(), p.lower.as_str()) {
                ("set" | "strike" | "pick" | "wake", "up")
                | ("hang" | "find", "out")
                | ("log", "in" | "on" | "off" | "out") => "RP",
                ("stay", "in" | "at")
                | ("concentrate" | "focus", "on")
                | ("speak", "with")
                | ("listen" | "respond" | "talk", "to") => "IN",
                _ => return false,
            };
            if !p.has(tag) {
                return false;
            }
            p.prefer(|pos| pos == tag || pos == "TO");
            true
        });
        if simple || particle {
            control.prefer(|pos| pos.starts_with("VB"));
            bare.prefer(|pos| pos == "VB");
        }
    }
}
