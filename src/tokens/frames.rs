//! Context that crosses individual chunk boundaries. Prefer only actual
//! dictionary readings. If neither analysis is supported, do nothing.
use super::Token;

fn bare(t: &Token) -> bool {
    t.readings.iter().any(|r| r.pos == "VB")
}

fn finite(t: &Token) -> bool {
    t.has("VBP") || t.has("VBZ") || t.has("VBD") || t.has("MD")
}

fn noun(t: &Token) -> bool {
    t.has("NN") && !t.has("IN") && !t.has("PRP") && !t.has("DT") && !t.has("MD")
}

fn plural(t: &Token) -> bool {
    t.has("NNS") || t.has("NNPS")
}

fn nominal_modifier(t: &Token) -> bool {
    (t.has("JJ") || t.has("VBG") || t.has("VBN") || noun(t)) && !t.has("IN")
}

// "other tested devices" vs "others ran away". An attributive
// participle can be followed by one intervening modifier. An unknown
// plural needs a visible plural ending and an explicit phrase boundary.
fn followed_by_plural(right: &[Token]) -> bool {
    for (i, t) in right.iter().take(3).enumerate() {
        if plural(t)
            || t.readings.is_empty()
                && t.raw.ends_with('s')
                && right
                    .get(i + 1)
                    .is_some_and(|n| n.has("PCT") || n.has("IN") || finite(n))
        {
            return true;
        }
        if !nominal_modifier(t) {
            break;
        }
    }
    false
}

// Auxiliary inversion requires a separate bare infinitive after the
// subject. Never infer a noun just from a plural-looking verb in "Can
// she reads these books?".
fn inverted(left: &[Token], word: &Token, right: &[Token]) -> bool {
    let [.., aux, det] = left else { return false };
    if !(aux.has("MD") || matches!(aux.lower.as_str(), "do" | "did")) {
        return false;
    }
    let subject = (det.has("NNP")
        || matches!(det.lower.as_str(), "all" | "both" | "these" | "those"))
        && plural(word)
        || matches!(det.lower.as_str(), "that" | "this") && (noun(word) || word.has("JJ"));
    if !subject {
        return false;
    }
    let tail = if word.has("VBG") || word.has("JJ") && !noun(word) {
        // A participle must modify a separate subject head. "Could
        // this doing harm?" has no infinitive after the supposed head.
        let [head, tail @ ..] = right else {
            return false;
        };
        if !noun(head) {
            return false;
        }
        tail
    } else {
        right
    };
    let tail = match tail {
        [adv, rest @ ..] if adv.lower == "not" || adv.has("RB") && !adv.has("VB") => rest,
        _ => tail,
    };
    tail.first().is_some_and(bare)
}

// A quantifier can be a singular subject. Retain an explicit predicate
// before an infinitive, reported clause or passive. This runs after the
// general determiner preference, so inspect the original readings.
fn singular_subject(left: &[Token], word: &Token, right: &[Token]) -> bool {
    let [.., subject] = left else { return false };
    if !matches!(
        subject.lower.as_str(),
        "each" | "either" | "neither" | "this"
    ) || !word.has("NNS")
    {
        return false;
    }
    let Some(verb) = word.original_readings().iter().find(|r| r.pos == "VBZ") else {
        return false;
    };
    match subject.lower.as_str() {
        "each" => {
            // A following infinitive can also modify a noun ("each
            // groups to be tested"). Require a licensing predicate.
            matches!(right,[to,v,..] if to.has("TO") && bare(v))
                && matches!(
                    verb.lemma.as_str(),
                    "agree"
                        | "aim"
                        | "attempt"
                        | "begin"
                        | "choose"
                        | "claim"
                        | "decide"
                        | "expect"
                        | "hope"
                        | "intend"
                        | "learn"
                        | "need"
                        | "offer"
                        | "plan"
                        | "seek"
                        | "start"
                        | "strive"
                        | "try"
                        | "want"
                        | "work"
                )
                || matches!(right,[wh,..] if wh.has("WP") || wh.lower=="whatever")
                    && matches!(
                        verb.lemma.as_str(),
                        "do" | "know" | "ask" | "learn" | "choose" | "see"
                    )
        }
        "either" => matches!(right,[part,..] if part.has("VBN") && word.lower=="gets"),
        "neither" => {
            word.lower == "does"
                && right
                    .first()
                    .is_some_and(|s| s.has("VBG") || s.has("PRP_S"))
        }
        _ => {
            matches!(right,[adj,prep,..] if adj.has("JJ") && prep.has("TO") &&
            word.original_readings().iter().any(|r| matches!(r.lemma.as_str(),"look"|"seem"|"feel"|"sound")))
                || matches!(right,[object,attr,head,..] if noun(object) && attr.has("VBG") && plural(head))
        }
    }
}

fn classify(left: &[Token], word: &mut Token, right: &[Token]) {
    let [prefix @ .., p] = left else { return };
    if singular_subject(left, word, right) {
        word.set_readings(
            word.original_readings()
                .iter()
                .filter(|r| r.pos == "VBZ")
                .cloned()
                .collect(),
        );
        return;
    }
    if word.lower == "'d"
        && !word.space
        && p.has("PRP_S")
        && right.first().is_some_and(|v| bare(v) && !v.has("VBN"))
    {
        // A bare verb selects would, but a past participle still allows had.
        word.prefer(|s| s == "MD");
        return;
    }
    if !word.has("VB") && !word.has("NN") {
        return;
    }
    if inverted(left, word, right) {
        word.prefer(|s| s.starts_with("JJ") || s.starts_with("NN"));
    } else if p.lower == "other"
        && word.has("VB")
        && nominal_modifier(word)
        && followed_by_plural(right)
    {
        word.prefer(|s| s.starts_with("JJ") || s.starts_with("NN") || matches!(s, "VBN" | "VBG"));
    } else if word.has("VBG")
        && word.original_readings().iter().any(|r| r.pos == "RB")
        && word.original_readings().iter().any(|r| r.pos == "JJ")
        && p.has("PRP_S")
        && (matches!(right,[v,obj,..] if v.has("VBP") && obj.has("PRP_O"))
            || matches!(right,[head,punct,..] if plural(head) && punct.raw=="!" && prefix.last().is_some_and(|w|w.raw==",")))
    {
        // The default pronoun + verb preference discarded the readings
        // of an intensifier before a finite verb or within a vocative.
        word.set_readings(
            word.original_readings()
                .iter()
                .filter(|r| matches!(r.pos.as_str(), "RB" | "JJ"))
                .cloned()
                .collect(),
        );
    } else if matches!(p.lower.as_str(), "begin" | "began" | "does")
        && word.has("JJ")
        && word.has("VBD")
        && followed_by_plural(right)
        && prefix
            .last()
            .is_some_and(|t| plural(t) || t.has("PRP_S") || t.has("WP") || t.has("MD"))
    {
        word.prefer(|s| s == "JJ");
    } else if p.lower == "ones"
        && word.has("NN")
        && (word.has("VBG") && matches!(right,[to,v,..] if to.has("TO") && bare(v))
            || word.has("VBN") && right.first().is_some_and(|prep| prep.has("IN")))
    {
        word.prefer(|s| matches!(s, "VBN" | "VBG"));
    } else if p.lower == "'s"
        && word.has("RB")
        && word.has("NN")
        && prefix
            .last()
            .is_some_and(|t| matches!(t.lower.as_str(), "who" | "it"))
        && matches!(right, [adj,boundary,..] if adj.has("JJ") && boundary.has("PCT"))
    {
        word.prefer(|s| s == "RB");
    } else if p.lower == "not"
        && word.has("JJ")
        && noun(word)
        && matches!(prefix,[..,adv,copula] if adv.lower=="here" && matches!(copula.lower.as_str(),"is"|"was"|"'s"))
        && right.first().is_some_and(|t| t.has("PCT") || t.has("IN"))
    {
        word.prefer(|s| s == "JJ");
    } else if word.lower == "in"
        && word.has("IN")
        && word.has("NN")
        && noun(p)
        && matches!(prefix,[..,there,be,neg] if there.lower=="there"
            && matches!(be.lower.as_str(),"are"|"were") && neg.lower=="no")
        && matches!(right,[det,..] if det.has("DT") || det.has("PRP$"))
    {
        // The locative starts a separate phrase, not a second
        // singular head (the noun sense of "in" as in "an in").
        word.prefer(|s| s == "IN");
    } else if word.lower == "no"
        && matches!(prefix,[..,there] if there.lower=="there")
        && matches!(p.lower.as_str(), "are" | "were")
        // Keep all readings for a singular head. A following plural
        // licenses an intervening modifier, not just any noun after no.
        && matches!(right, [item,rest @ ..] if nominal_modifier(item) && followed_by_plural(rest))
    {
        word.prefer(|s| s == "DT");
    } else if p.lower == "no"
        && matches!(prefix,[..,there,be] if there.lower=="there" && matches!(be.lower.as_str(),"are"|"were"))
        && nominal_modifier(word)
        && followed_by_plural(right)
    {
        word.prefer(|s| s.starts_with("JJ") || matches!(s, "VBN" | "VBG"));
    } else if word.lower == "left"
        && word.has("VBN")
        && noun(p)
        && prefix.last().is_some_and(|count| count.has("CD"))
        && right
            .first()
            .is_some_and(|t| t.has("PCT") || t.has("IN") || t.has("TO"))
    {
        word.prefer(|s| s == "VBN");
    } else if p.has("CD")
        && matches!(prefix,[..,there,be] if there.lower=="there" && matches!(be.lower.as_str(),"are"|"were"))
        && word.has("RB")
        && word.has("IN")
        && right.first().is_some_and(|t| t.has("PCT"))
    {
        word.prefer(|s| s == "RB");
    } else if p.lower == "some" && word.lower == "have" && matches!(right,[v,..] if v.has("VBN")) {
        word.prefer(|s| s == "VBP");
    } else if p.lower == "those"
        && prefix.last().is_some_and(|t| t.lower == "do")
        && bare(word)
        && matches!(right,[adj,q,..] if adj.has("JJ") && q.raw=="?")
    {
        word.prefer(|s| s == "VB");
    } else if matches!(p.lower.as_str(), "have" | "has" | "had")
        && word.has("VBD")
        && noun(word)
        && !word.has("VBN")
        // A noun sense of the past form is insufficient: an ordinary
        // plural may be a direct object ("has saw birds in the sky").
        // Require a tool component or the trace of the tool instead.
        && word.lower == "saw"
        && matches!(right,[head,prep,..] if prep.has("IN") && head.readings.iter()
            .any(|r|r.pos=="NNS" && matches!(r.lemma.as_str(),
                "blade"|"cut"|"handle"|"mark"|"tooth"|"track")))
    {
        word.prefer(|s| s.starts_with("NN"));
    } else if p.lower == "from"
        && noun(word)
        && word.has("JJ")
        && matches!(
            word.lower.as_str(),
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
        )
        && matches!(right,[to,rank,boundary,..] if to.lower=="to"
            && rank.original_readings().iter().any(|r|r.pos=="JJS")
            && (boundary.has("IN") || boundary.has("PCT")))
    {
        // Standalone positions in a ranking are nouns. Do not change
        // adjectives describing quality in a comparison ("bad to ...").
        word.prefer(|s| s.starts_with("NN"));
    } else if word.has("VBP")
        && noun(word)
        && (p.lower == "job" && matches!(prefix,[..,at,det] if at.lower=="at" && det.lower=="the")
            || matches!(prefix,[..,governor,some] if some.lower=="some" && noun(p)
                    && !p.has("JJ") && (governor.has("IN") || governor.has("VB")))
                && right
                    .first()
                    .is_some_and(|t| plural(t) || t.lower == "that"))
    {
        word.prefer(|s| s.starts_with("NN"));
    }
}

pub(super) fn disambiguate(ts: &mut [Token]) {
    for sentence in ts.split_inclusive_mut(|t| t.last) {
        for i in 1..sentence.len() {
            let (left, rest) = sentence.split_at_mut(i);
            let (word, right) = rest.split_first_mut().unwrap();
            classify(left, word, right);
        }
    }
}

// Some constructions are not locally ambiguous: both the pronoun and
// the verb, or both the participle and the noun, keep their true tags.
// Use a bounded syntactic guard on the offending analysis only, never
// immunize words against unrelated rules or edit the output post hoc.
pub(crate) fn distinct_roles(id: &str, ts: &[Token], a: usize, b: usize) -> bool {
    if super::scope::separate(id, ts, a, b) {
        return true;
    }
    let word = &ts[a];
    let before = &ts[a.saturating_sub(8)..a];
    let after = &ts[b + 1..ts.len().min(b + 9)];
    match id {
        // In an embedded question "how much" can measure the action of
        // the subject. "How much books you ..." has no such predicate.
        "MUCH_COUNTABLE" => {
            matches!(before,[.., intro,how] if how.lower=="how" && !intro.raw.is_empty())
                && matches!(after,[subject,tail @ ..] if plural(subject) &&
                (tail.first().is_some_and(finite) || matches!(tail,[adv,verb,..] if adv.has("RB") && finite(verb))))
        }
        // The predicate must agree with the head. Otherwise a noun
        // modifier with a verb reading ("search tools") can look like
        // a predicate in a real missing-contraction error.
        "YOUR" => matches!(after,[attr,head,pred,..] if attr.has("VBG") && noun(head)
            && (pred.has("MD") || pred.has("VBD") || !plural(head) && pred.has("VBZ")
                || plural(head) && pred.has("VBP")
                || pred.lower=="of" && before.last().is_some_and(|t|t.lower=="all"))),
        "MAY_BE" => {
            word.lower == "may"
                && before
                    .last()
                    .is_some_and(|t| t.has("PRP_S") || t.has("NN") || t.has("DT"))
                && matches!(after,[it,end,..] if it.lower=="it" && end.has("PCT"))
        }
        "HAVE_A_VBN" => {
            matches!(before,[..,aux,subject] if matches!(aux.lower.as_str(),"do"|"does"|"did") && subject.has("PRP_S"))
                && after.first().is_some_and(noun)
        }
        "PROGRESSIVE_VERBS" => {
            ts[b].lower == "fitting"
                && matches!(after,[object,prep,..] if
            (plural(object) || object.raw.len()>=2 && object.raw.bytes().all(|c|c.is_ascii_uppercase()))
            && matches!(prep.lower.as_str(),"in"|"on"|"to"|"into"|"with"|"onto"))
        }
        // The understood object of a contact relative controls the
        // participle: the person [I want [driving the car]].
        "AFFORD_VBG" => matches!(before,[..,det,head,subject,action] if noun(head) &&
            (det.has("DT") || det.has("PRP$")) && subject.has("PRP_S") &&
            action.readings.iter().any(|r|matches!(r.lemma.as_str(),"want"|"learn"))),
        "AGREEMENT_QUESTION" => matches!(after,[det,tail @ ..] if det.has("DT") &&
            tail.iter().take(5).take_while(|t|nominal_modifier(t)).enumerate().any(|(i,t)|
                i>=2 && plural(t) && tail.get(i+1).is_some_and(bare))),
        "IM_I_M" => {
            word.raw == "IM"
                && (before.last().is_some_and(|t| t.raw == "(")
                    && after.first().is_some_and(|t| t.raw == ")" || noun(t))
                    || before.last().is_some_and(|t| {
                        t.raw.len() >= 2 && t.raw.bytes().all(|c| c.is_ascii_uppercase())
                    }) && after
                        .first()
                        .is_some_and(|t| t.raw.starts_with(char::is_uppercase)))
        }
        // The same imperative can be marked at "be please" or only
        // "please". It starts the request after a conditional clause.
        "MD_BE_NON_VBP" | "SHOULD_BE_DO" | "MUST_BE_DO" => {
            ts[b].lower == "please"
                && ts[..a]
                    .iter()
                    .rev()
                    .take(24)
                    .take_while(|t| !t.raw.is_empty())
                    .any(|t| matches!(t.lower.as_str(), "if" | "unless" | "whether"))
                && (after.first().is_some_and(bare)
                    || matches!(after,[adv,verb,..] if adv.has("RB") && bare(verb)))
        }
        "WERE_WHERE" => {
            word.lower == "were"
                && matches!(before,[..,det,head,subject] if det.has("DT") && noun(head) && subject.has("PRP_S"))
                && matches!(after,[link,verb,..] if (link.has("IN") || link.has("VBN")) && verb.has("VBD"))
        }
        "MANY_NN" => {
            matches!(before,[..,there,be,neg] if there.lower=="there" &&
            matches!(be.lower.as_str(),"were"|"are") && neg.lower=="not")
                && ts[b].has("JJ")
                && after.first().is_some_and(|f| f.has("PCT"))
        }
        "IT_IS" | "IT_IS_2" => {
            word.lower == "it"
                && ts[b].lower == "'s"
                && (matches!(after,[kind,of,adj,..] if kind.lower=="kind" && of.lower=="of" && adj.has("JJ"))
                    || matches!(after,[adj,end,..] if adj.has("JJ") && end.has("PCT") && before.last().is_some_and(|t|t.lower=="is"))
                    || matches!(after,[verb,adv,..] if verb.has("VBG") && adv.has("RB") && before.last().is_some_and(clause_verb))
                    || matches!(after,[prep,head,..] if prep.lower=="like" && plural(head))
                    || matches!(after,[degree,adj,..] if degree.has("RBS") && adj.has("JJ") && before.last().is_some_and(clause_verb)))
        }
        "I_LOWERCASE" => matches!(after,[be,det,kind,..] if be.lower=="is" && det.has("DT") &&
            matches!(kind.lower.as_str(),"complex"|"imaginary"|"variable"|"index"|"unit"|"number")),
        "WANT_TO_NN" => {
            ts[b].has("NNP")
                && matches!(after,[owner,head,..] if !owner.space && owner.lower=="'s" && noun(head))
        }
        "ALLOW_TO_DO" => {
            matches!(
                word.lower.as_str(),
                "access" | "entry" | "admission" | "permission"
            ) && word
                .original_readings()
                .iter()
                .any(|r| r.pos.starts_with("NN"))
                && after.first().is_some_and(|t| t.has("TO"))
        }
        "TO_NON_BASE" => {
            word.has("NNS")
                // Recipient of a passive, not an infinitive selected
                // by "want", "need", etc. before a numeric object.
                && matches!(before,[..,be,part,to] if to.has("TO")
                    && be.readings.iter().any(|r|r.lemma=="be") && part.has("VBN"))
                && matches!(after,[start,dash,end,..] if super::number(start) &&
            matches!(dash.raw,"-"|"–") && super::number(end))
        }
        "PEOPLE_VBZ" => {
            matches!(before,[..,which,of,det,people] if which.has("W") && of.lower=="of"
            && det.original_readings().iter().any(|r|r.pos.starts_with("PRP$") || r.pos=="DT")
            && people.lower=="people")
                || matches!(before,[..,action,deg,count,adj,people] if action.has("VBG") &&
                deg.has("RB") && count.lower=="many" && adj.has("JJ") && people.lower=="people")
                || matches!(before,[..,head,of,adj,people] if noun(head) && !plural(head) && of.lower=="of"
                && (adj.has("JJ") || adj.has("VBN")) && people.lower=="people")
        }
        "COMMA_COMPOUND_SENTENCE_2" => {
            word.lower == "but"
                && (matches!((before,after),([..,adj],[adv,second,head,..]) if adj.has("JJ") && adv.has("RB")
                && second.has("JJ") && noun(head))
                    || matches!((before,after),([..,det,head],[no,second,..]) if det.has("DT") && noun(head)
                && no.lower=="no" && noun(second)))
        }
        _ => false,
    }
}

fn clause_verb(t: &Token) -> bool {
    t.original_readings().iter().any(|r| {
        r.pos.starts_with("VB")
            && matches!(
                r.lemma.as_str(),
                "hear"
                    | "accept"
                    | "believe"
                    | "argue"
                    | "think"
                    | "know"
                    | "see"
                    | "realize"
                    | "find"
                    | "understand"
            )
    })
}
