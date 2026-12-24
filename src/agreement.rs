//! Narrow, dictionary-backed checks. Do not treat a tag chosen from one
//! reading and a lemma chosen from another as evidence for an edit.
use crate::{morphology::title, Finding, Lexicon, Reading, Replacement, Token};
use std::collections::{BTreeSet, HashMap};

mod complements;
mod control;
mod en_number;
mod infinitive;
mod perfect;
mod ru;

fn emit(out: &mut Vec<Finding>, t: &Token, id: &str, ru: bool, message: &str, replacement: String) {
    let replacement = if t.raw.starts_with(char::is_uppercase) {
        title(&replacement)
    } else {
        replacement
    };
    if replacement != t.raw {
        out.push(Finding::new(
            t.start..t.end,
            id,
            "GRAMMAR",
            if ru {
                "Грамматика"
            } else {
                "Grammar"
            },
            message,
            vec![replacement],
        ));
    }
}

fn unique<I: IntoIterator<Item = String>>(values: I) -> Option<String> {
    let mut values = values.into_iter();
    let first = values.next()?;
    values.all(|other| other == first).then_some(first)
}

fn exact(t: &Token, tag: &str) -> bool {
    t.readings.iter().any(|r| r.pos == tag)
}

// Only for unrecognised spellings. Prefer an independently verified
// negative construction to unrelated, edit-distance neighbours. In
// particular, leave legitimate noun forms such as "небыли" alone.
pub(crate) fn verb_spelling(word: &str, lex: &Lexicon, speller: &crate::Speller) -> Option<String> {
    if let Some(verb) = word.strip_prefix("не") {
        if verb.chars().count() >= 3
            && speller.accepts(verb)
            && lex.analyze(verb).iter().any(|r| {
                r.pos.starts_with("VB:Past:")
                    || r.pos.starts_with("VB:Real:")
                    || r.pos.starts_with("VB:Fut:")
            })
        {
            return Some(format!("не {verb}"));
        }
    }
    // Recover person, tense, gender and number from the prefixed verb,
    // then request the corresponding imperfective form from the dictionary.
    if !word.starts_with("лож") || word.ends_with("ся") || word.ends_with("сь") {
        return None;
    }
    let readings = lex.analyze(&format!("по{word}"));
    let forms = readings
        .iter()
        .filter(|r| r.lemma == "положить" && r.pos.starts_with("VB:"))
        .flat_map(|r| {
            let target = r.pos.replace(":PFV", ":IMPFV").replace(":Fut:", ":Real:");
            lex.generate("класть", |p| p == target)
        });
    unique(forms).filter(|s| speller.accepts(s))
}

pub(crate) fn english(text: &str, tokens: &[Token], lex: &Lexicon, out: &mut Vec<Finding>) {
    for sentence in tokens.split_inclusive(|t| t.last) {
        let ts = if sentence.first().is_some_and(|t| t.raw.is_empty()) {
            &sentence[1..]
        } else {
            sentence
        };
        let Some(first) = ts.first() else { continue };
        control::check(text, ts, out);
        en_number::partitive(ts, out);
        complements::english(text, ts, lex, out);
        perfect::check(ts, lex, out);
        // A gerund with its own predicate is a valid subject. Only suggest
        // a contraction in a complete sentence with no finite predicate.
        if first.lower == "their"
            && ts.len() >= 5
            && ts.get(1).is_some_and(|t| t.has("VBG"))
            && ts.get(2).is_some_and(|t| {
                matches!(
                    t.lower.as_str(),
                    "for" | "at" | "to" | "with" | "from" | "on" | "in" | "by"
                )
            })
            && ts[3].has("PRP_O")
            && ts.last().is_some_and(|t| matches!(t.raw, "." | "!"))
            && ts[4..ts.len() - 1].iter().all(|t| {
                !t.has("MD")
                    && !t.has("VBD")
                    && !t.has("VBZ")
                    && (!t.has("VBP") || t.has("NN"))
                    && !t.has("PCT")
                    && !t.has("CC")
            })
        {
            emit(
                out,
                first,
                "LR_FALLBACK_EN_THEIR_PROGRESSIVE",
                false,
                "If this is a complete statement, use the contraction of “they are”.",
                "they're".into(),
            );
        }
        if let [subject, adjective, comma, conjunction, rest @ ..] = ts {
            if subject.lower == "its"
                && adjective.has("JJ")
                && !adjective.has("NN")
                && comma.raw == ","
                && matches!(conjunction.lower.as_str(), "and" | "but" | "so" | "yet")
                && rest
                    .iter()
                    .take(5)
                    .any(|t| t.has("VBZ") || t.has("VBP") || t.has("VBD") || t.has("MD"))
            {
                emit(
                    out,
                    subject,
                    "LR_FALLBACK_EN_ITS_PREDICATE",
                    false,
                    "Consider the contraction of “it is” before this predicate.",
                    "it's".into(),
                );
            }
        }
        // Simple declaratives only. Avoid conditionals, coordinated
        // heads, amounts and varieties of collective-noun agreement.
        if matches!(
            first.lower.as_str(),
            "the" | "this" | "these" | "my" | "your" | "his" | "her" | "our" | "their"
        ) {
            let mut i = 1;
            while i <= 3
                && ts.get(i).is_some_and(|t| t.has("JJ"))
                && ts.get(i + 1).is_some_and(|n| n.has("NN") || n.has("JJ"))
            {
                i += 1;
            }
            if let (Some(head), Some(verb)) = (ts.get(i), ts.get(i + 1)) {
                let plural = exact(head, "NNS");
                let singular = exact(head, "NN");
                let uncertain = head.has("NNP")
                    || head.has("NN:U")
                    || head.has("CD")
                    || matches!(
                        head.lower.as_str(),
                        "team"
                            | "family"
                            | "committee"
                            | "group"
                            | "company"
                            | "staff"
                            | "government"
                            | "class"
                            | "audience"
                            | "crowd"
                            | "jury"
                            | "police"
                            | "council"
                            | "majority"
                            | "couple"
                            | "band"
                            | "public"
                            | "number"
                            | "series"
                            | "species"
                            | "headquarters"
                            | "news"
                    );
                if !uncertain && plural != singular {
                    if singular {
                        en_number::present(verb, lex, out);
                    }
                    let correction = match (plural, verb.lower.as_str()) {
                        (false, "were") => Some("was"),
                        (true, "was") => Some("were"),
                        _ => None,
                    };
                    if let Some(correct) = correction {
                        emit(
                            out,
                            verb,
                            "LR_FALLBACK_EN_PAST_NUMBER",
                            false,
                            "Check the number of the subject and the past form of “be”.",
                            correct.into(),
                        );
                    }
                }
            }
        }
        // Inverted perfect: require a subject and a bare verb. Avoid
        // possessive questions ("Have you any ...?") and causatives.
        if matches!(first.lower.as_str(), "have" | "has" | "had")
            && ts.last().is_some_and(|t| t.raw == "?")
            && ts.get(1).is_some_and(|s| s.has("PRP_S"))
        {
            let mut i = 2;
            while i <= 3
                && ts
                    .get(i)
                    .is_some_and(|t| t.has("RB") && !t.has("VB") && !t.has("NN"))
            {
                i += 1;
            }
            if let Some(verb) = ts.get(i).filter(|t| {
                exact(t, "VB")
                    && !t.has("VBN")
                    && !t.has("MD")
                    && !t.has("DT")
                    && !t.has("JJ")
                    && !t.has("IN")
                    && !matches!(t.lower.as_str(), "be" | "have" | "do" | "need" | "want")
            }) {
                let object = ts.get(i + 1).is_some_and(|t| t.has("DT") || t.has("PRP"));
                if !verb.has("NN") || object {
                    let forms = verb
                        .readings
                        .iter()
                        .filter(|r| r.pos == "VB")
                        .flat_map(|r| lex.generate(&r.lemma, |p| p == "VBN"));
                    if let Some(form) = unique(forms) {
                        emit(
                            out,
                            verb,
                            "LR_FALLBACK_EN_PERFECT_QUESTION",
                            false,
                            "Use the past participle in a perfect-tense question.",
                            form,
                        );
                    }
                }
            }
        }
    }
}

fn nominative(reading: &Reading) -> Option<&str> {
    let mut parts = reading.pos.split(':');
    if parts.next()? != "NN" || !matches!(parts.next()?, "Anim" | "Inanim") {
        return None;
    }
    let gender = parts.next()?;
    let number = parts.next()?;
    if parts.next()? != "Nom" {
        return None;
    }
    match number {
        "PL" => Some("PL"),
        "Sin" if matches!(gender, "Masc" | "Fem" | "Neut") => Some(gender),
        _ => None,
    }
}

// Locative phrase + past predicate + postposed subject. The transitive
// case is unsafe if the following noun could be a direct object.
fn postposed(text: &str, ts: &[Token], lex: &Lexicon, out: &mut Vec<Finding>) {
    let Some([verb, tail @ ..]) = ru::postposed_predicate(ts) else {
        return;
    };
    if let Some(form) = ru::counted_people(verb, tail, lex) {
        emit(
            out,
            verb,
            "LR_FALLBACK_RU_PAST_SUBJECT",
            true,
            "С количественной группой здесь возможно множественное число.",
            form,
        );
        return;
    }
    // Only the numeral one agrees with a singular head this way. In
    // particular, do not infer gender from a genitive after two or five.
    let (numeral, tail) = match tail {
        [one, more @ ..]
            if one.readings.iter().any(|r| {
                r.lemma == "один" && r.pos.starts_with("Num:") && r.pos.ends_with(":Nom")
            }) =>
        {
            (Some(one), more)
        }
        _ => (None, tail),
    };
    let (adj, rest) = match tail {
        // A modifier can also be a noun or surname ("старые", "чёрная").
        // Require a separate, agreeing nominative head in that case.
        [word, more @ ..]
            if word.has("ADJ:Posit:")
                && (!word.has("NN:")
                    || word.raw.starts_with(char::is_lowercase)
                        && more.first().is_some_and(|head| {
                            head.readings
                                .iter()
                                .filter_map(nominative)
                                .any(|target| exact(word, &format!("ADJ:Posit:{target}:Nom")))
                        })) =>
        {
            (Some(word), more)
        }
        _ => (None, tail),
    };
    let Some(subject) = rest.first() else { return };
    let after = match &rest[1..] {
        [p, dependent, more @ ..]
            if p.has("PREP")
                && dependent
                    .readings
                    .iter()
                    .any(|r| r.pos.starts_with("NN:") && !r.pos.ends_with(":Nom")) =>
        {
            more
        }
        more => more,
    };
    if !after
        .iter()
        .all(|t| matches!(t.raw, "." | "!" | "?" | "…" | "»" | "”"))
        // A matching nominative adjective can disambiguate a noun
        // from its infinitive homograph ("глубокая пропасть").
        || subject.readings.iter().any(|r| {
            r.pos.starts_with("VB:") && (adj.is_none() || !r.pos.starts_with("VB:INF:"))
        })
        || subject.raw.starts_with(char::is_uppercase)
    {
        return;
    }
    let mut readings = verb
        .readings
        .iter()
        .filter(|r| r.pos.starts_with("VB:Past:"));
    let Some(past) = readings.next() else { return };
    if readings.next().is_some()
        || (!past.pos.contains(":INTR:") && subject.readings.iter().any(|r| r.pos.ends_with(":V")))
        || (!matches!(past.lemma.as_str(), "остаться" | "оставаться")
            && ru::adverbial_measure(subject, adj))
    {
        return;
    }
    let Some((features, old)) = past.pos.rsplit_once(':') else {
        return;
    };
    let Some(target) = unique(
        subject
            .readings
            .iter()
            .filter_map(nominative)
            .map(str::to_owned),
    ) else {
        return;
    };
    // In the inverse case, the verb and the noun independently agree:
    // repair only the nominative modifier. Do not infer case from an
    // ambiguous object of a transitive verb.
    if let Some(a) = adj.filter(|a| {
        target == old
            && target != "PL"
            && numeral.is_none()
            && past.pos.contains(":INTR:")
            && !subject.has("VB:")
            && !a.has("NN:")
            && !a.has("VB:")
            && a.raw == a.lower
            && !exact(a, &format!("ADJ:Posit:{target}:Nom"))
    }) {
        let tag = format!("ADJ:Posit:{target}:Nom");
        if let Some(form) = unique(
            a.readings
                .iter()
                .filter(|r| {
                    matches!(
                        r.pos.as_str(),
                        "ADJ:Posit:Masc:Nom" | "ADJ:Posit:Fem:Nom" | "ADJ:Posit:Neut:Nom"
                    )
                })
                .flat_map(|r| lex.generate(&r.lemma, |p| p == tag)),
        ) {
            out.push(Finding::new(
                a.start..subject.end,
                "Unify_Adj_NN_gender",
                "GRAMMAR",
                "Грамматика",
                "Проверьте согласование определения с подлежащим.",
                vec![format!("{form}{}", &text[a.end..subject.end])],
            ));
        }
    }
    if target == old
        || adj.is_some_and(|a| !exact(a, &format!("ADJ:Posit:{target}:Nom")))
        || numeral.is_some_and(|n| !exact(n, &format!("Num:{target}:Nom")))
    {
        return;
    }
    let tag = format!("{features}:{target}");
    if let Some(form) = unique(lex.generate(&past.lemma, |p| p == tag)) {
        emit(
            out,
            verb,
            "LR_FALLBACK_RU_PAST_SUBJECT",
            true,
            "Проверьте согласование глагола прошедшего времени с подлежащим после него.",
            form,
        );
    }
}

fn adjective(adj: &Token, noun: &Token, prep: Option<&Token>, lex: &Lexicon) -> Option<String> {
    let mut forms = BTreeSet::new();
    let mut agreement = false;
    for r in &noun.readings {
        let Some((base, case)) = r.pos.rsplit_once(':') else {
            continue;
        };
        if !base.starts_with("NN:") || !base.ends_with(":Sin") {
            continue;
        }
        let gender = base.split(':').nth(2)?;
        if !matches!(gender, "Masc" | "Fem" | "Neut") {
            continue;
        }
        let tag = format!("ADJ:Posit:{gender}:{case}");
        for a in &adj.readings {
            if !a.pos.starts_with("ADJ:Posit:") || a.pos.rsplit(':').next() != Some(case) {
                continue;
            }
            if a.pos == tag {
                agreement = true;
            }
            if case == "Nom" && prep.is_some_and(|t| t.has("PREP")) {
                continue;
            }
            if case == "Nom"
                && prep.is_some_and(|t| {
                    t.readings
                        .iter()
                        .any(|r| r.pos.starts_with("VB:") && r.pos.contains(":TRANS:"))
                })
            {
                continue;
            }
            let variants = lex.generate(&a.lemma, |p| p == tag);
            // Feminine instrumental adjectives have two endings: -ой/-ою
            // or -ей/-ею. This is one analysis, not an ambiguity between
            // lemmas. Prefer the ordinary spelling only when *both* forms
            // are attested for the same tag and lemma.
            for form in &variants {
                if gender == "Fem"
                    && case == "T"
                    && (form.ends_with("ою") || form.ends_with("ею"))
                    && form
                        .strip_suffix('ю')
                        .is_some_and(|stem| variants.contains(&format!("{stem}й")))
                {
                    continue;
                }
                forms.insert(form.clone());
            }
        }
    }
    if agreement {
        return None;
    }
    unique(forms)
}

pub(crate) fn russian(text: &str, tokens: &[Token], lex: &Lexicon, out: &mut Vec<Finding>) {
    // A literal predicate is not the indefinite expression targeted by
    // the XML warning. Restrict this exception to the exact marker.
    out.retain_mut(|f| {
        if f.rule.id == "vopreki_NN" {
            // A zero-width SENT_START can share the first word's offset.
            let at = tokens.partition_point(|t| t.end <= f.span.start);
            return !(tokens.get(at).is_some_and(|t| t.start == f.span.start)
                && ru::thanking(&tokens[at..], f.span.end));
        }
        if !matches!(f.rule.id.as_str(), "NO_KAK_POPALO" | "Comma_before_kak") {
            return true;
        }
        let at = tokens.partition_point(|t| t.start < f.span.start);
        if let [comma, right @ ..] = &tokens[at..] {
            let idiom = f.rule.id == "NO_KAK_POPALO";
            let end = if idiom { 1 } else { 2 };
            if comma.raw == "," && right.get(end).is_some_and(|v| v.end == f.span.end) {
                let keep_comma = if idiom {
                    ru::literal_popalo(right)
                } else {
                    ru::free_comparison(&tokens[..at], right)
                };
                if keep_comma {
                    return false;
                }
                // The marker consumes the space after the comma. Do not
                // join the replacement to the preceding word when the XML
                // renderer trims the space at the start of a suggestion.
                if text[..comma.start].ends_with(char::is_alphanumeric) {
                    for r in &mut f.replacements {
                        if r.value.starts_with(char::is_alphabetic) {
                            r.value.insert(0, ' ');
                        }
                    }
                }
            }
        }
        true
    });
    complements::russian(tokens, lex, out);
    // Enrich existing warnings. Supplemental matches below keep the
    // corresponding IDs and markers, including when a rule is disabled.
    let mut gender = HashMap::new();
    let mut coordinated = HashMap::new();
    for f in out.iter_mut().filter(|f| f.replacements.is_empty()) {
        let span = (f.span.start, f.span.end);
        match f.rule.id.as_str() {
            "Unify_Adj_NN_gender" => {
                gender.insert(span, f);
            }
            "Verb_number" => {
                coordinated.insert(span, f);
            }
            _ => {}
        }
    }
    for sentence in tokens.split_inclusive(|t| t.last) {
        let ts = if sentence.first().is_some_and(|t| t.raw.is_empty()) {
            &sentence[1..]
        } else {
            sentence
        };
        if !coordinated.is_empty() {
            for window in ts.windows(4) {
                let [a, conjunction, b, verb] = window else {
                    unreachable!()
                };
                if conjunction.lower != "и" {
                    continue;
                }
                if let Some(f) = coordinated.get_mut(&(a.start, verb.end)) {
                    if let Some(form) = ru::paired_names(a, b, verb, lex) {
                        f.replacements.push(Replacement {
                            value: format!("{}{form}", &text[a.start..verb.start]),
                        });
                    }
                }
            }
        }
        for (i, pair) in ts.windows(2).enumerate() {
            let (a, n) = (&pair[0], &pair[1]);
            if let Some(f) = gender.get_mut(&(a.start, n.end)) {
                if let Some(form) = adjective(a, n, i.checked_sub(1).map(|j| &ts[j]), lex) {
                    let word = if a.raw.starts_with(char::is_uppercase) {
                        title(&form)
                    } else {
                        form
                    };
                    f.replacements.push(Replacement {
                        value: word + &text[a.end..n.end],
                    });
                }
            }
        }
    }
    for sentence in tokens.split_inclusive(|t| t.last) {
        let ts = if sentence.first().is_some_and(|t| t.raw.is_empty()) {
            &sentence[1..]
        } else {
            sentence
        };
        postposed(text, ts, lex, out);
        infinitive::check(ts, lex, out);
        let clause = match ts {
            [dash, rest @ ..] if matches!(dash.raw, "—" | "–" | "«") => rest,
            _ => ts,
        };
        if let [first, second, tail @ ..] = clause {
            if let Some(form) = ru::initial_dative(first, second, tail, lex) {
                out.push(Finding::new(
                    first.start..second.end,
                    "vopreki_NN",
                    "STYLE",
                    "Стиль",
                    "После предлога «благодаря» нужен дательный падеж.",
                    vec![format!("{}{form}", &text[first.start..second.start])],
                ));
            }
            if let Some(form) = ru::nominal_reflexive(first, second, tail, lex) {
                emit(
                    out,
                    second,
                    "LR_FALLBACK_RU_REFLEXIVE",
                    true,
                    "Здесь нужна форма третьего лица, без мягкого знака.",
                    form,
                );
            }
        }
        if let [name, verb, tail @ ..] = clause {
            if let Some(form) = ru::named_past(name, verb, tail, lex) {
                out.push(Finding::new(
                    name.start..verb.end,
                    "SoglasovanieNN_Verb",
                    "GRAMMAR",
                    "Грамматика",
                    "Проверьте согласование глагола прошедшего времени с именем.",
                    vec![format!("{}{form}", &text[name.start..verb.start])],
                ));
            }
        }
        for (i, pair) in ts.windows(2).enumerate() {
            let (left, right) = (&pair[0], &pair[1]);
            if let Some(form) = ru::certainty(&ts[..i], left, &ts[i + 1..]) {
                emit(
                    out,
                    left,
                    "LR_RU_CERTAINTY",
                    true,
                    "Если имеется в виду отсутствие сомнений, нужна одна «н». Две «н» возможны при описании манеры поведения.",
                    form,
                );
            }
            if !right.space {
                continue;
            }
            if let Some((form, end)) = ru::garment(left, &ts[i + 1..], lex) {
                out.push(Finding::new(
                    left.start..end,
                    "Logical_odel_nadel",
                    "LOGIC",
                    "Логические ошибки",
                    "Одевают кого-то, а предмет одежды надевают.",
                    vec![format!("{form}{}", &text[left.end..end])],
                ));
            }
            // The XML rule skips adjective/noun homonyms. In a phrase
            // like "над старым рекой" the preposition and a second,
            // unambiguous inanimate instrumental give us more context.
            if i > 0
                && matches!(
                    ts[i - 1].lower.as_str(),
                    "под" | "над" | "за" | "перед" | "между"
                )
                && left.raw.starts_with(char::is_lowercase)
                && left.has("NN:")
                && left
                    .readings
                    .iter()
                    .any(|r| r.pos.starts_with("ADJ:Posit:") && r.pos.ends_with(":T"))
                && !right.readings.is_empty()
                && right
                    .readings
                    .iter()
                    .all(|r| r.pos.starts_with("NN:Inanim:") && r.pos.ends_with(":Sin:T"))
                && ts.get(i + 2).is_some_and(|t| t.has("VB:"))
            {
                if let Some(form) = adjective(left, right, Some(&ts[i - 1]), lex) {
                    out.push(Finding::new(
                        left.start..right.end,
                        "Unify_Adj_NN_gender",
                        "GRAMMAR",
                        "Грамматика",
                        "Проверьте согласование прилагательного и существительного в творительном падеже.",
                        vec![form + &text[left.end..right.end]],
                    ));
                }
            }
            if i > 0 && left.has("ADJ:MPR:") {
                if let Some(form) = ru::possessive(&ts[..i], left, right, lex) {
                    emit(
                        out,
                        left,
                        "LR_FALLBACK_RU_POSSESSIVE",
                        true,
                        "Проверьте число притяжательного местоимения перед существительным.",
                        form,
                    );
                }
            }
            if ru::negated_be(&ts[..=i], right, &ts[i + 2..]) {
                emit(
                    out,
                    right,
                    "LR_RU_NEGATED_BE",
                    true,
                    "Частицу «не» с глаголом «быть» пишут раздельно.",
                    "не были".into(),
                );
            }
            // Third person belongs to the imported SoglasovaniePNN_Verb.
            // Do not recreate it when that rule is explicitly disabled.
            if matches!(left.lower.as_str(), "мы" | "вы")
                && !right.has("NN:")
                && !right.has("ADJ:Posit:")
                && !right.has("VB:INF:")
                && !right.readings.iter().any(|r| r.pos.ends_with(":PL"))
            {
                if let Some(form) = ru::past_plural(right, lex) {
                    emit(
                        out, right, "LR_FALLBACK_RU_PRONOUN_PAST", true,
                        "С этим местоимением глагол прошедшего времени ставится во множественном числе.",
                        form,
                    );
                }
            }
            // Dative experiencer + reflexive infinitive. Use the actual
            // lemma and validate its third-person form against the lexicon.
            if left.has("PNN:")
                && left.readings.iter().any(|r| r.pos.contains(":D:"))
                && right.has("VB:INF:")
                && right.lower.ends_with("ться")
                && ts.get(i + 2).is_some_and(|n| n.has("VB:INF:"))
            {
                if let Some(base) = right.readings.iter().find(|r| {
                    r.pos.starts_with("VB:INF:")
                        && matches!(
                            r.lemma.as_str(),
                            "нравиться"
                                | "хотеться"
                                | "приходиться"
                                | "казаться"
                                | "удаваться"
                                | "доводиться"
                        )
                }) {
                    if let Some(form) = unique(lex.generate(&base.lemma, |p| {
                        p.starts_with("VB:Real:") && p.ends_with(":Sin:P3")
                    })) {
                        emit(
                            out,
                            right,
                            "LR_FALLBACK_RU_REFLEXIVE",
                            true,
                            "Здесь нужна личная форма глагола, а не инфинитив.",
                            form,
                        );
                    }
                }
            }
            if &text[left.end..right.start] == " " && ru::needs_comma(&ts[..=i], &ts[i + 1..]) {
                out.push(Finding::new(
                    left.end..right.end,
                    "LR_RU_CLAUSE_COMMA",
                    "PUNCTUATION",
                    "Пунктуация",
                    "Перед придаточной частью здесь обычно нужна запятая.",
                    vec![format!(", {}", right.raw)],
                ));
            }
        }
    }
}
