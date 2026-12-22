//! Bounded frames with a governor and an independently verified complement.
//! Prefer silence to guessing a head across a clause or a compound noun.
use super::{emit, unique, Finding, Lexicon, Token};

// A preposition may also have a noun reading ("in", for example).
// Once the preceding word can be the head, don't consume it as a
// modifier by looking past the very delimiter we require at the end.
fn boundary(t: &Token) -> bool {
    matches!(
        t.raw,
        "." | "!"
            | "?"
            | ";"
            | "in"
            | "on"
            | "at"
            | "who"
            | "that"
            | "why"
            | "from"
            | "is"
            | "was"
            | "has"
    )
}

/// "One of the best players": agreement of the set, not of the subject.
fn members(ts: &[Token], lex: &Lexicon, out: &mut Vec<Finding>) {
    let [one, of, det, tail @ ..] = ts else {
        return;
    };
    let mut words = tail;
    if one.lower != "one" || of.lower != "of" || !(det.lower == "the" || det.has("PRP$")) {
        return;
    }
    for _ in 0..3 {
        match words {
            [adj, next, ..]
                if (adj.has("JJ") || matches!(adj.lower.as_str(), "most" | "least"))
                    && (next.has("NN") || next.has("JJ"))
                    && !boundary(next) =>
            {
                words = &words[1..]
            }
            _ => break,
        }
    }
    let [head, end, ..] = words else { return };
    if !boundary(end)
        || !head.raw.chars().all(char::is_lowercase)
        || matches!(
            head.lower.as_str(),
            "family"
                | "team"
                | "group"
                | "crew"
                | "staff"
                | "crowd"
                | "gang"
                | "class"
                | "committee"
                | "company"
                | "band"
                | "government"
                | "public"
                | "audience"
                | "community"
                | "party"
                | "club"
                | "jury"
                | "board"
                | "press"
                | "cast"
                | "herd"
                | "pack"
        )
        || head
            .original_readings()
            .iter()
            .any(|r| matches!(r.pos.as_str(), "NNS" | "NNPS" | "NN:U"))
    {
        return;
    }
    let Some(lemma) = unique(
        head.original_readings()
            .iter()
            .filter(|r| matches!(r.pos.as_str(), "NN" | "NN:UN"))
            .map(|r| r.lemma.clone()),
    ) else {
        return;
    };
    if let Some(form) = unique(
        lex.generate(&lemma, |tag| tag == "NNS")
            .into_iter()
            .filter(|s| {
                lex.analyze(s)
                    .iter()
                    .any(|r| r.pos == "NNS" && r.lemma == lemma)
            }),
    ) {
        emit(
            out,
            head,
            "LR_EN_PARTITIVE_SET",
            false,
            "Use a plural count noun for the group following “one of”.",
            form,
        );
    }
}

// Only complete embedded questions ending in a personal pronoun. No
// inversion in a quoted question, no intervention in "what is it like?".
fn indirect(text: &str, words: &[Token], out: &mut Vec<Finding>) {
    let [.., head, wh, be, subj, punct] = words else {
        return;
    };
    if !matches!(punct.raw, "." | "?" | "!")
        || !matches!(
            head.lower.as_str(),
            "know"
                | "knows"
                | "knew"
                | "wonder"
                | "wonders"
                | "wondered"
                | "asked"
                | "remember"
                | "understand"
        )
        || !matches!(wh.raw, "what" | "where" | "how" | "who" | "when")
        || !matches!(
            (be.raw, subj.raw),
            ("is" | "was", "it" | "he" | "she")
                | ("are" | "were", "they" | "we" | "you")
                | ("am" | "was", "I")
        )
        || &text[be.end..subj.start] != " "
    {
        return;
    }
    out.push(Finding::new(
        be.start..subj.end,
        "LR_EN_EMBEDDED_ORDER",
        "GRAMMAR",
        "Grammar",
        "Use statement word order in an indirect question.",
        vec![format!("{} {}", subj.raw, be.raw)],
    ));
}

pub(super) fn english(text: &str, ts: &[Token], lex: &Lexicon, out: &mut Vec<Finding>) {
    indirect(text, ts, out);
    for (i, word) in ts.iter().enumerate() {
        if word.lower == "one" {
            members(&ts[i..], lex, out);
        }
        // Active causative only. A passive needs "to"; a purpose clause
        // following a noun or a reflexive is not this construction.
        let [subject, verb, object, to, base, ..] = &ts[i..] else {
            continue;
        };
        if subject.has("PRP_S")
            && matches!(
                verb.lower.as_str(),
                "make" | "makes" | "made" | "let" | "lets"
            )
            && matches!(
                object.lower.as_str(),
                "me" | "you" | "him" | "her" | "us" | "them"
            )
            && to.raw == "to"
            && base.original_readings().iter().any(|r| r.pos == "VB")
            && &text[to.end..base.start] == " "
            && !base.has("NNP")
        {
            out.push(Finding::new(
                to.start..base.end,
                "LR_EN_CAUSATIVE_BASE",
                "GRAMMAR",
                "Grammar",
                "Use the bare infinitive after active “make” or “let” and its object.",
                vec![base.raw.into()],
            ));
        }
    }
}

// A personal subject rules out inversion ("здесь работает врач").
// Animate occupations only: never rewrite a duration or a direct object.
pub(super) fn russian(ts: &[Token], lex: &Lexicon, out: &mut Vec<Finding>) {
    for window in ts.windows(4) {
        let [subject, verb, noun, end] = window else {
            continue;
        };
        if !matches!(subject.lower.as_str(), "я" | "ты" | "он" | "она")
            || !matches!(end.raw, "." | "!" | "?")
            || !verb.readings.iter().any(|r| {
                matches!(r.lemma.as_str(), "работать" | "стать")
                    && (r.pos.starts_with("VB:Past:")
                        || r.pos.starts_with("VB:Real:")
                        || r.pos.starts_with("VB:Fut:"))
            })
            || !noun.raw.chars().all(char::is_lowercase)
            || noun
                .original_readings()
                .iter()
                .any(|r| r.pos.ends_with(":T") || r.pos.starts_with("VB:"))
        {
            continue;
        }
        let Some(lemma) = unique(
            noun.original_readings()
                .iter()
                .filter(|r| r.pos.starts_with("NN:Anim:") && r.pos.ends_with(":Sin:Nom"))
                .map(|r| r.lemma.clone()),
        ) else {
            continue;
        };
        if !matches!(
            lemma.as_str(),
            "врач"
                | "учитель"
                | "инженер"
                | "программист"
                | "повар"
                | "воспитатель"
                | "продавец"
                | "водитель"
                | "переводчик"
                | "дизайнер"
                | "журналист"
                | "строитель"
                | "адвокат"
                | "юрист"
                | "директор"
                | "бухгалтер"
                | "редактор"
                | "художник"
                | "педагог"
                | "музыкант"
                | "писатель"
                | "актёр"
                | "архитектор"
                | "менеджер"
        ) {
            continue;
        }
        let forms = lex.generate(&lemma, |tag| {
            tag.starts_with("NN:Anim:") && tag.ends_with(":Sin:T")
        });
        if let Some(form) = unique(forms) {
            emit(
                out,
                noun,
                "LR_RU_OCCUPATION_CASE",
                true,
                "Для обозначения профессии здесь обычно нужен творительный падеж.",
                form,
            );
        }
    }
}
