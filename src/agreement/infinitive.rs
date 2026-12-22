//! A request, order or instruction can control an infinitive across its
//! animate object. A finite verb elsewhere is not evidence of a missing ь.
use super::{emit, unique, Finding, Lexicon, Token};

fn object_case(verb: &Token) -> Option<&'static str> {
    let readings = verb.original_readings();
    let lemma = &readings.first()?.lemma;
    // Do not reverse a purpose infinitive and a finite predicate:
    // «Уговорить его вернутся родители».
    if !readings.iter().all(|r| {
        r.lemma == *lemma
            && (r.pos.starts_with("VB:Past:")
                || r.pos.starts_with("VB:Real:")
                || r.pos.starts_with("VB:Fut:")
                || r.pos.starts_with("VB:IMP:"))
    }) {
        return None;
    }
    match lemma.as_str() {
        "просить"
        | "попросить"
        | "упросить"
        | "умолять"
        | "умолить"
        | "заставлять"
        | "заставить"
        | "уговаривать"
        | "уговорить"
        | "убеждать"
        | "убедить"
        | "принуждать"
        | "принудить"
        | "вынуждать"
        | "вынудить"
        | "учить"
        | "научить"
        | "призывать"
        | "призвать" => Some(":V"),
        "велеть"
        | "приказать"
        | "приказывать"
        | "советовать"
        | "посоветовать"
        | "позволять"
        | "позволить"
        | "разрешать"
        | "разрешить"
        | "предложить"
        | "предлагать"
        | "запретить"
        | "запрещать"
        | "рекомендовать"
        | "поручить"
        | "поручать"
        | "помочь"
        | "помогать" => Some(":D"),
        _ => None,
    }
}

fn animate_object(token: &Token, case: &str) -> bool {
    let readings = token.original_readings();
    // Genitive and accusative often coincide («брата», «его»), but an
    // alternative nominative («учителя», «дочери») can be the next subject.
    if readings.iter().any(|r| {
        r.pos.contains(":Nom")
            || !(r.pos.starts_with("PNN:")
                || r.pos.starts_with("NN:Anim:")
                || r.pos.starts_with("NN:Name:")
                || r.pos.starts_with("NN:Fam:"))
    }) {
        return false;
    }
    readings.iter().any(|r| {
        if r.pos.starts_with("PNN:") {
            r.pos.contains(case)
                && r.pos
                    .rsplit_once(':')
                    .is_some_and(|(_, person)| matches!(person, "P1" | "P2" | "P3"))
        } else {
            r.pos.ends_with(case)
                && (r.pos.starts_with("NN:Anim:") || token.raw.starts_with(char::is_uppercase))
        }
    })
}

fn infinitive(word: &Token, lex: &Lexicon) -> Option<String> {
    let stem = word.raw.strip_suffix("тся")?;
    let readings = word.original_readings();
    let lemma = &readings.first()?.lemma;
    if !readings.iter().all(|r| {
        r.lemma == *lemma
            && (r.pos.starts_with("VB:Real:") || r.pos.starts_with("VB:Fut:"))
            && r.pos.ends_with(":P3")
    }) {
        return None;
    }
    // Only restore one soft sign, never substitute a different inflection
    // or another verb that happens to have a similar spelling.
    unique(lex.generate(lemma, |p| p.starts_with("VB:INF:")))
        .filter(|form| form.strip_suffix("ться") == Some(stem))
}

pub(super) fn check(tokens: &[Token], lex: &Lexicon, out: &mut Vec<Finding>) {
    for (i, target) in tokens.iter().enumerate().skip(2) {
        if !target.raw.ends_with("тся") {
            continue;
        }
        let left = match &tokens[..i] {
            [rest @ .., modifier]
                if matches!(
                    modifier.lower.as_str(),
                    "не" | "сразу"
                        | "немедленно"
                        | "поскорее"
                        | "скорее"
                        | "срочно"
                        | "снова"
                ) =>
            {
                rest
            }
            left => left,
        };
        let [.., governor, object] = left else {
            continue;
        };
        if object_case(governor).is_some_and(|case| animate_object(object, case)) {
            if let Some(form) = infinitive(target, lex) {
                emit(
                    out,
                    target,
                    "LR_RU_CONTROLLED_INFINITIVE",
                    true,
                    "Здесь нужен инфинитив: что делать или что сделать?",
                    form,
                );
            }
        }
    }
}
