//! Resolve dependencies that cross a nearby phrase or clause. The raw
//! dictionary readings, surface spelling and token positions never change.
use super::Token;

fn finite(t: &Token) -> bool {
    t.has("MD") || t.has("VBD") || t.has("VBZ") || t.has("VBP")
}

fn bare(t: &Token) -> bool {
    t.original_readings().iter().any(|r| r.pos == "VB")
}

fn verb(t: &Token, lemmas: &[&str]) -> bool {
    t.original_readings()
        .iter()
        .any(|r| r.pos.starts_with("VB") && lemmas.contains(&r.lemma.as_str()))
}

fn noun(t: &Token) -> bool {
    t.has("NN") && !t.has("IN") && !t.has("PRP") && !t.has("DT")
}

fn plural(t: &Token) -> bool {
    t.has("NNS") || t.has("NNPS")
}

fn title(t: &Token) -> bool {
    t.raw.starts_with(char::is_uppercase) && t.raw.len() >= 2
}

fn select(t: &mut Token, pos: &str) {
    t.set_readings(
        t.original_readings()
            .iter()
            .filter(|r| r.pos == pos)
            .cloned()
            .collect(),
    );
}

// A plural object followed by a contact relative ("the delays this
// causes") must be distinguished from a real determiner error ("install
// this updates"). Require a separate plural antecedent and a verb reading.
fn resolve(left: &[Token], t: &mut Token, right: &[Token]) {
    let [prefix @ .., p] = left else { return };
    if p.lower == "this"
        && t.has("NNS")
        && prefix.last().is_some_and(|w| plural(w) && !w.has("PRP"))
        && right
            .first()
            .is_some_and(|end| end.has("PCT") || end.has("IN"))
    {
        select(t, "VBZ");
    } else if t.has("NN")
        && t.has("VBZ")
        && (matches!(left,[..,here,det,head] if here.lower=="here" && det.has("DT") && noun(head))
            && right
                .first()
                .is_some_and(|link| link.has("IN") || link.has("RB"))
            || matches!(right,[wh,v,..] if wh.lower=="who" && v.has("VBZ"))
                && p.has("NNP")
                && verb(
                    t,
                    &["know", "care", "understand", "ask", "wonder", "decide"],
                )
            // A singular governor can precede a plural complement
            // ("a sign of the times comes ..."). Without a governor,
            // or with an attributive reading ("of the young trees"),
            // the plural noun may still belong to that complement.
            || matches!(left,[..,subject,prep,det,objects] if
                noun(subject) && !plural(subject) && prep.has("IN") && det.has("DT")
                && plural(objects) && !objects.original_readings().iter().any(|r| r.pos.starts_with("JJ")))
                && right.first().is_some_and(|link| {
                    link.has("IN") || link.has("TO") || link.has("RB") && !link.has("VB")
                }))
    {
        t.prefer(|s| s == "VBZ");
    } else if t.has("VBZ")
        && t.has("NNS")
        && p.lower == "does"
        && right.first().is_some_and(|t| t.has("IN") || t.has("PCT"))
        && (matches!(prefix,[..,rel] if rel.lower=="that" || rel.lower=="who")
            || verb(t, &["wonder", "price"])
                && prefix.last().is_some_and(|s| noun(s) || s.has("DT")))
    {
        // "does X" can have a plural object. Do not immunize an
        // inflected predicate before a second object or in questions.
        t.prefer(|s| s == "NNS");
    } else if t.has("VBD")
        && t.has("VBN")
        && noun(p)
        && left.iter().rev().take(4).any(|aux| aux.lower == "did")
        && matches!(right,[open,name,close,base,..] if
            matches!((open.raw,close.raw),("'","'")|("‘","’")|("\"","\"")|("“","”"))
            && title(name) && bare(base))
    {
        // A quoted title modifies the subject before its own predicate.
        t.prefer(|s| s == "VBN");
    } else if t.has("VBG")
        && p.has("PRP_S")
        && prefix.last().is_some_and(|v| v.first && verb(v, &["have"]))
        && right.first().is_some_and(plural)
    {
        // Pronoun preference can drop the attributive reading before
        // inversion is recognized. Restore only a dictionary adjective.
        select(t, "JJ");
    } else if matches!(left,[..,was,it] if was.lower=="was" && it.lower=="it")
        && matches!(right,[by,head,..] if by.lower=="by" && noun(head))
        && t.original_readings().iter().any(|r| r.pos == "NN:UN")
    {
        select(t, "NN:UN");
    } else if p.lower == "to"
        && matches!(prefix,[..,look,direction] if
        direction.lower=="forward" && verb(look,&["look"]))
        && verb(t, &["rain", "snow", "hail", "drizzle", "thunder", "sleet"])
        && right.first().is_some_and(|b| b.has("PCT") || b.has("CC"))
    {
        // Intransitive weather nouns are complements of prepositional
        // "to". Restore the mass reading removed by the infinitive bias.
        select(t, "NN:U");
    } else if t.has("VB")
        && t.has("NN")
        && (matches!(p.lower.as_str(), "are" | "were")
            && matches!(right,[modifier,head,..] if noun(modifier) && plural(head))
            || matches!(left,[..,copula,adv] if verb(copula,&["be"]) && adv.has("RB"))
                && right
                    .first()
                    .is_some_and(|n| n.raw.contains('-') && n.raw.ends_with("ed")))
    {
        t.prefer(|s| s.starts_with("NN") || s == "VBN");
    } else if p.lower == "the"
        && t.has("JJ")
        && t.has("VBD")
        && matches!(right,[predicate,end,..] if predicate.has("VBP") && end.has("PCT"))
    {
        // A substantivized adjective ("the educated") can stand for a
        // group. Avoid narrowing a past verb without a separate predicate.
        t.prefer(|s| s == "JJ");
    } else if t.has("VBD")
        && p.lower == "forward"
        && t.has("VBN")
        && prefix.last().is_some_and(|x| x.lower == "please")
        && right.first().is_some_and(noun)
    {
        t.prefer(|s| s == "VBN");
    } else if p.lower == "other"
        && t.has("VBD")
        && t.has("VBN")
        && matches!(right,[brand,head,..] if brand.raw.len()>1 && brand.raw.bytes().all(|b|b.is_ascii_uppercase()) && plural(head))
    {
        t.prefer(|s| s == "VBN");
    }
}

pub(super) fn disambiguate(tokens: &mut [Token]) {
    for sentence in tokens.split_inclusive_mut(|t| t.last) {
        for i in 1..sentence.len() {
            let (left, tail) = sentence.split_at_mut(i);
            let (t, right) = tail.split_first_mut().unwrap();
            if t.has("VB") || t.has("NNS") {
                resolve(left, t, right);
            }
        }
    }
}

// Coordinated classifiers ("garden and farm supplies") take their
// number from the shared head. A directly coordinated plural ("garden
// and farms") is not evidence of a classifier. A parenthesized label
// can disambiguate a technical term without changing its number.
fn shared_plural(after: &[Token]) -> bool {
    let skip_label = |pos: usize| {
        if matches!(after.get(pos..),Some([open,abbr,close,..])
        if open.raw=="(" && close.raw==")" && title(abbr) && abbr.raw.len()<=6)
        {
            pos + 3
        } else {
            pos
        }
    };
    let mut i = skip_label(0);
    if matches!(after.get(i..),Some([comma,attr,..]) if comma.raw=="," && (attr.has("JJ") || noun(attr)))
    {
        i += 2;
    }
    let Some([link, attr, ..]) = after.get(i..) else {
        return false;
    };
    if !matches!(link.lower.as_str(), "and" | "or")
        || plural(attr)
        || !(attr.has("JJ") || noun(attr) || attr.has("VBN"))
    {
        return false;
    }
    i += 2;
    if after.get(i).is_some_and(|n| noun(n) && !plural(n)) {
        i += 1;
    }
    after.get(skip_label(i)).is_some_and(plural)
}

// In coordinated possessives the head comes after the last apostrophe.
// Do not infer a genitive from a stray apostrophe or 's + finite verb.
fn possessed(after: &[Token]) -> bool {
    let [suffix, tail @ ..] = after else {
        return false;
    };
    if suffix.space || suffix.lower != "'s" {
        return false;
    }
    let tail = match tail {
        [and, owner, mark, rest @ ..]
            if and.lower == "and" && noun(owner) && !mark.space && mark.lower == "'s" =>
        {
            rest
        }
        _ => tail,
    };
    matches!(tail,[head,..] if noun(head) && !plural(head) && !head.has("VBZ"))
}

fn paired_relative(before: &[Token], after: &[Token]) -> bool {
    let Some(rel) = after
        .first()
        .filter(|t| matches!(t.lower.as_str(), "who" | "which" | "whose"))
    else {
        return false;
    };
    let Some(idx) = before.iter().rposition(|t| t.lower == rel.lower) else {
        return false;
    };
    // Repetition alone is not enough: "Who stayed and who went?".
    idx > 0
        && noun(&before[idx - 1])
        && before[idx + 1..].iter().any(finite)
        && !before[idx + 1..].iter().any(|t| t.has("PCT"))
}

fn cleft(before: &[Token]) -> bool {
    // "It is the X [we get from ...] that ...". Only the focus X
    // controls the second predicate, not the nearest noun in the aside.
    let Some(i) = before.iter().position(|t| t.lower == "it") else {
        return false;
    };
    matches!(&before[i+1..],[aux,det,head,subject,v,tail @ ..] if
        verb(aux,&["be"]) && det.has("DT") && noun(head) && !plural(head)
        && subject.has("PRP_S") && finite(v) && tail.first().is_some_and(|x|x.has("IN"))
        && tail.last().is_some_and(|x|x.lower=="that"))
}

// The governor of a plural predicate can precede an entire parenthesis
// or restrictive clause. Never jump across a sentence boundary.
fn embedded(id: &str, before: &[Token], w: &Token, after: &[Token]) -> bool {
    match id {
        "PLURAL_THAT_AGREEMENT" => cleft(before),
        "PLURAL_VERB_AFTER_THIS" => {
            matches!(before,[..,head,on,wh,sub,aux,pred] if w.lower=="this" &&
                plural(head) && on.has("IN") && wh.has("WRB") && sub.has("PRP_S") && aux.has("MD") && bare(pred))
                || matches!(before,[..,head,on,wh,to,pred] if w.lower=="this" && plural(head)
                    && on.has("IN") && wh.has("WRB") && to.has("TO") && bare(pred))
                || w.lower == "that"
                    && before.last().is_some_and(|v| {
                        verb(
                            v,
                            &[
                                "demand",
                                "request",
                                "propose",
                                "suggest",
                                "insist",
                                "recommend",
                                "require",
                            ],
                        )
                    })
        }
        "DO_TO" => {
            matches!(before,[..,head,who,v] if plural(head) &&
            (who.has("NNP") || who.has("PRP_S")) && v.has("VBZ"))
                && matches!(after,[neg,v,..] if matches!(neg.lower.as_str(),"not"|"n't") && bare(v))
        }
        "NON3PRS_VERB" => {
            w.has("VBZ")
                && matches!(before,[..,what,person,aux,v,obj] if what.lower=="what" &&
            person.has("PRP_S") && aux.has("MD") && verb(v,&["give","offer","show","tell","teach","send"])
            && obj.has("PRP_O"))
        }
        "I_DONT_DT" => {
            w.lower == "each"
                && after.first().is_some_and(bare)
                && before
                    .iter()
                    .rev()
                    .take(4)
                    .any(|p| matches!(p.lower.as_str(), "we" | "you" | "they"))
        }
        "AFFORD_VBG" => matches!(before,[..,det,kind,of,head,subject,v] if
            det.has("DT") && matches!(kind.lower.as_str(),"type"|"kind"|"sort") &&
            of.lower=="of" && noun(head) && subject.has("PRP_S") && verb(v,&["want","need"])),
        "ADMIT_ENJOY_VB" => {
            // Infinitive of purpose after an object question versus a
            // verb complement. Require an explicit object gap.
            verb(w, &["recommend", "suggest"])
                && before
                    .iter()
                    .rev()
                    .take(10)
                    .any(|t| matches!(t.lower.as_str(), "what" | "which"))
                && matches!(before,[..,object,aux,subject] if noun(object) && aux.has("MD") && subject.has("PRP_S"))
                || matches!(after,[name,title_word,..] if title(name) && title(title_word))
                    && verb(w, &["recommend"])
        }
        "BY_PASSIVE_PARTICIPLE_BE" => {
            // A repeated predicate may be elided after the modal.
            (matches!(before,[..,cc,sub,modal] if cc.has("CC") && (sub.has("NNP") || sub.has("PRP_S")) && modal.has("MD"))
                && matches!(after,[gerund,object,..] if gerund.has("VBG") &&
                    (object.has("PRP_O") || object.has("DT") || noun(object) || object.has("RB"))))
                || matches!(before,[..,base,clitic] if clitic.lower=="'d" && !clitic.space && bare(base)
                    && base.raw.len()>=2 && base.raw.bytes().all(|c|c.is_ascii_uppercase()))
        }
        "PRP_COMMA" => {
            matches!(before,[..,it,perception,to] if it.lower=="it" && verb(perception,&["seem","appear","occur"])
             && to.lower=="to")
                && matches!(after,[subject,pred,..] if subject.has("PRP_S") && finite(pred))
        }
        "COMMA_COMPOUND_SENTENCE" | "COMMA_COMPOUND_SENTENCE_2" => {
            matches!(w.lower.as_str(), "and" | "or") && paired_relative(before, after)
                || w.lower == "so"
                    && matches!(after,[adv,subject,v,..] if adv.has("RB") &&
                    adv.lower.ends_with("ly") && subject.has("NNP") && v.has("VBD"))
        }
        "CONFUSION_OF_ME_I" => {
            // A directional adjunct can follow a coordinated object
            // ("and me home"). It does not license a reflexive without
            // an antecedent ("they drove her and myself home").
            w.lower == "me"
                && matches!(after,[direction,..] if direction.has("RB") && direction.has("VB"))
                && before.iter().rev().take(12).any(|v| {
                    verb(
                        v,
                        &["bring", "drive", "get", "invite", "send", "take", "walk"],
                    )
                })
        }
        _ => false,
    }
}

// A comparative clause requires a separate predicate. The mere presence
// of "like" is insufficient: it may itself govern a possessive object.
fn comparative(before: &[Token]) -> bool {
    matches!(before,[..,action,like_word] if like_word.lower=="like" &&
        verb(action,&["act","seem","look","sound","taste","smell","feel","behave","talk","flow"]))
        || matches!(before,[..,action,item,like_word] if like_word.lower=="like" && noun(item)
            && verb(action,&["drink","eat","use","spend","consume"]))
}

pub(super) fn separate(id: &str, ts: &[Token], a: usize, b: usize) -> bool {
    let w = &ts[a];
    let end = &ts[b];
    let before = &ts[a.saturating_sub(24)..a];
    let before = &before[before
        .iter()
        .rposition(|t| t.raw.is_empty())
        .map_or(0, |i| i + 1)..];
    let after = &ts[b + 1..ts.len().min(b + 17)];
    let after = &after[..after
        .iter()
        .position(|t| t.raw.is_empty())
        .unwrap_or(after.len())];
    match id {
        "A_COLLECTIVE_OF_NN" | "THERE_RE_MANY" | "A_LOT_OF_NN" => shared_plural(after),
        // Both existential patterns can match the same span in the
        // past tense. Resolve the head before overlap prioritization.
        "THERE_S_MANY" | "THERE_WAS_MANY" | "EACH_EVERY_NNS" => possessed(after),
        "AGREEMENT_SENT_START" => {
            w.lower == "'s"
                && !w.space
                && matches!(before,[..,each,owner] if
            each.lower=="each" && plural(owner))
                && after.first().is_some_and(noun)
        }
        "IT_IS_JJ_TO_VBG" => shared_plural(after),
        "UKRAINE_NO_THE" => {
            matches!(after,[cc,name,head,..] if cc.lower=="and" && title(name) && noun(head))
        }
        "VERB_NOUN_CONFUSION" => {
            matches!(before,[..,v,det] if verb(v,&["set","put","pick","bring","hold","hang","look"]) && det.has("DT"))
                && end.lower == "up"
                && after.first().is_some_and(|t| t.has("PCT") || t.has("IN"))
        }
        "TYPO_FORM_FROM" => {
            matches!(before,[..,to,adv] if to.lower=="to"
              && adv.original_readings().iter().any(|r|r.pos.starts_with("RB")))
                && after.first().is_some_and(|d| d.has("PRP$") || d.has("DT"))
                && bare(w)
        }
        "A_INFINITIVE" => {
            title(end) && matches!(after,[name,head,..] if title(name) && title(head))
        }
        "THIS_NNS" if w.lower == "this" => {
            matches!(after,[aux,object,..] if aux.lower=="does" && plural(object) && verb(object,&["wonder","price"]))
        }
        "COLD_COULD" => {
            matches!(before,[..,det,adj] if det.has("DT") && adj.has("JJ"))
                && matches!(after,[head,tail,..] if noun(head) && (tail.has("PCT") || tail.has("RB") || tail.has("JJ")))
        }
        "BEEN_PART_AGREEMENT" => {
            bare(w)
                && before.last().is_some_and(|cop| verb(cop, &["be"]))
                && before
                    .windows(2)
                    .any(|p| p[0].has("TO") && p[1].lower == "do")
                && before
                    .iter()
                    .any(|t| matches!(t.lower.as_str(), "all" | "what"))
        }
        "PRP_MD_NN" => {
            matches!(before,[..,neg] if neg.lower=="nor")
                && matches!(after,[subject,predicate,..] if subject.has("PRP_S") && finite(predicate))
                || matches!(after,[pred,object,..] if bare(pred) && object.has("PRP$"))
                    && end.has("JJ")
        }
        "MD_BASEFORM" => {
            title(w)
                && (w.has("NN") || w.has("VBG"))
                && after.first().is_some_and(bare)
                && before
                    .last()
                    .is_some_and(|name| name.has("NNP") && title(name))
        }
        "LOSE_LOSS" => {
            matches!(after,[be,det,..] if be.lower=="be" && det.has("DT"))
                && matches!(before,[..,wh,aux] if wh.has("WRB") && aux.has("MD"))
        }
        "CONSEQUENCES_OF_FOR" => end.lower == "to" && after.first().is_some_and(bare),
        "THIS_NNS" => {
            matches!(before,[..,v,indefinite,of] if verb(v,&["let","make","help"]) && of.lower=="of"
            && (indefinite.has("DT") || indefinite.has("CD")))
                && bare(end)
        }
        "IT_IS_2" => {
            comparative(before)
                && (end.has("NN:")
                    || matches!(after,[substance,stop,..] if substance.has("NN:") && stop.has("PCT")))
                || matches!(before,[..,p] if p.lower=="as")
                    && matches!(after,[name,event,mark,..] if title(name) && title(event) && mark.lower=="'s")
        }
        "THEYRE_THEIR" => {
            comparative(before)
                && matches!(after,[degree,head,..] if degree.has("JJS") && plural(head))
        }
        "TOO_TO" => matches!(after,[neg,..] if neg.lower=="n't" && !neg.space) && end.has("MD"),
        "LETS_LET" => {
            w.lower == "let" && end.lower == "'s" && end.has("PRP_O")
                || w.lower == "lets"
                    && matches!(after,[particle,det,..] if particle.has("RP") && (det.has("PRP$") || det.has("DT")))
        }
        "VERB_APOSTROPHE_S" => {
            matches!(before,[..,name,dot] if !w.space && !dot.space && dot.raw=="." && name.raw.len()==1)
        }
        "PREPOSITION_VERB" => {
            matches!(after,[dot,ext,..] if !dot.space && dot.raw=="." && !ext.space
            && matches!(ext.lower.as_str(),"py"|"js"|"rs"|"rb"|"sh"|"ts"|"php"))
        }
        "ARROWS" => {
            before
                .windows(4)
                .rev()
                .take_while(|p| p[3].raw != ">")
                .any(|p| {
                    p[0].raw == "<"
                        && p[1].raw == "!"
                        && p[2].raw == "-"
                        && p[3].raw == "-"
                        && p[1..].iter().all(|t| !t.space)
                })
                && end.raw == ">"
        }
        "IVE_CONTRACTION" => {
            matches!(before,[..,name,initial,dot] if title(name) && initial.raw.len()==1
            && initial.raw.starts_with(char::is_uppercase) && dot.raw=="." && !dot.space)
                && matches!(after,[aux,..] if aux.has("MD") || aux.has("VBZ"))
        }
        "LOWERCASE_MONTHS" => {
            w.lower == "march"
                && before
                    .last()
                    .is_some_and(|p| p.lower == "'s" || p.has("PRP$"))
        }
        "FREE_REIGN" => title(w) && title(end) && after.first().is_some_and(title),
        _ => embedded(id, before, w, after),
    }
}
