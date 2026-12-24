//! Surface tokenization and contextual readings. Byte offsets always point
//! into the original UTF-8 input; conversion to UTF-16 happens at the API.
use crate::{Language, Lexicon, Reading};
use regex::Regex;
use std::{collections::HashMap, sync::LazyLock};

mod clauses;
mod control;
mod evidence;
mod frames;
mod groups;
mod nominals;
mod partitives;
mod relations;
mod scope;
mod sentence;
mod subjects;

pub(crate) use frames::distinct_roles;
pub(crate) use relations::{letter_label, unrelated_predicate};

// A preposition or coordination licenses a negated attribute only when
// the possessive actually begins a complete NP with a distinct head.
pub(crate) fn negated_attribute(ts: &[Token], i: usize) -> bool {
    ts.get(i + 1).is_some_and(|next| next.lower == "not")
        && ts[i].chunks.iter().any(|tag| tag.starts_with("B-NP-"))
        && nominals::possessive(&ts[..i], &ts[i..])
            .is_some_and(|head| ts[head].chunks.iter().any(|tag| tag.starts_with("E-NP-")))
}

#[derive(Debug, Default)]
pub struct Token<'a> {
    pub raw: &'a str,
    pub lower: String,
    pub start: usize,
    pub end: usize,
    pub space: bool,
    pub readings: Vec<Reading>,
    pub first: bool,
    pub last: bool,
    pub chunks: Vec<&'static str>,
    /// Only spelling of this token, never grammar or the entire sentence.
    pub ignore_spelling: bool,
    original: Option<Vec<Reading>>,
}

impl<'a> Token<'a> {
    pub(crate) fn capture(raw: &'a str, start: usize, end: usize) -> Self {
        Self {
            raw,
            start,
            end,
            ..Default::default()
        }
    }
    pub fn original_readings(&self) -> &[Reading] {
        self.original.as_deref().unwrap_or(&self.readings)
    }
    pub(crate) fn has(&self, prefix: &str) -> bool {
        self.readings.iter().any(|r| r.pos.starts_with(prefix))
    }
    pub(crate) fn prefer(&mut self, keep: impl Fn(&str) -> bool) {
        // Neither the empty subset nor the full set changes a token.
        if self.readings.len() < 2 {
            return;
        }
        let subset: Vec<_> = self
            .readings
            .iter()
            .filter(|r| keep(&r.pos))
            .cloned()
            .collect();
        self.set_readings(subset);
    }
    pub(crate) fn set_readings(&mut self, subset: Vec<Reading>) {
        if !subset.is_empty() && subset != self.readings {
            // More than one contextual pass may narrow the same token.
            let previous = std::mem::replace(&mut self.readings, subset);
            self.original.get_or_insert(previous);
        }
    }
}

/// Tokenize with context. On exhaustion of the context budget, returns
/// native-only analysis. Use [`try_tokenize`] to distinguish this case.
pub fn tokenize<'a>(lex: &Lexicon, text: &'a str) -> Vec<Token<'a>> {
    try_tokenize(lex, text).unwrap_or_else(|_| native_tokens(lex, text, true, true))
}

/// Same as [`tokenize`], but return an error instead of falling back
/// when the trusted pack exceeds its per-request pattern work budget.
pub fn try_tokenize<'a>(lex: &Lexicon, text: &'a str) -> Result<Vec<Token<'a>>, &'static str> {
    segments(lex, text, true)
}

pub(crate) fn segments<'a>(
    lex: &Lexicon,
    text: &'a str,
    split: bool,
) -> Result<Vec<Token<'a>>, &'static str> {
    let mut result = native_tokens(
        lex,
        text,
        split,
        lex.context.is_empty() || lex.context.needs_chunks(),
    );
    if !lex.context.is_empty() {
        lex.context.apply(lex, &mut result)?;
        for token in &mut result {
            token.chunks.clear();
        }
        chunks(&mut result, lex.lang);
        groups::annotate(&mut result, lex.lang);
    }
    Ok(result)
}

fn native_tokens<'a>(
    lex: &Lexicon,
    text: &'a str,
    split: bool,
    with_chunks: bool,
) -> Vec<Token<'a>> {
    static TOKENS: LazyLock<Regex> = LazyLock::new(|| {
        // A dot in a domain must not create a sentence whose subject
        // looks like a pronoun (e.g. the suffix ".it"). Keep trailing
        // punctuation outside the match and do not swallow "end.Next".
        Regex::new(concat!(
            r"(?i:https?://[a-z0-9./_?&=%#~+:-]*[a-z0-9/_#-])",
            r"|(?i:[a-z0-9._%+-]{1,64}@(?:[a-z0-9-]{1,63}\.){1,6}[a-z]{2,24})\b",
            // Quoted identifier ranges in technical prose. Keep prose,
            // mismatched quotes and unquoted doubled periods visible.
            r"|'[A-Za-z_][A-Za-z_0-9]*\.\.[A-Za-z_][A-Za-z_0-9]*'",
            // A country-code suffix can follow an existing domain.
            // Bare word.word is not evidence for a URL.
            r"|(?i:(?:www\.(?:[a-z0-9-]{1,63}\.){1,4}|(?:[a-z0-9-]{1,63}\.){1,4}(?:com|edu|gov|net|org)\.)[a-z]{2})\b",
            r"|`[A-Za-z_][A-Za-z_0-9]*\.\.[A-Za-z_][A-Za-z_0-9]*`",
            r"|(?i:(?:[a-z0-9][a-z0-9-]{0,62}\.){1,6}(?:com|org|net|edu|info|gov|io|it|ru|de|fr|uk|test|example))\b",
            r"|\p{L}+(?:[-‐‑'’]\p{L}+)*|[0-9]{4}-[0-9]{2}-[0-9]{2}\b|[0-9]+(?:st|nd|rd|th)\b|\p{N}+|[^\s]"
        )).unwrap()
    });
    let mut result: Vec<Token> = vec![];
    let mut cache = HashMap::new();
    let mut end = 0;
    static EN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"(?:[A-Z]+-)?[0-9]+['’][sS]\b|[0-9]+(?:[a-zA-Z]+[0-9]+){{2,}}\b|\p{{L}}+(?:[0-9]+\p{{L}}+)+[0-9]*\b|{}",
            TOKENS.as_str()
        ))
        .unwrap()
    });
    let regex = if lex.lang == Language::English {
        &*EN
    } else {
        &*TOKENS
    };
    for m in regex.find_iter(text) {
        let raw = m.as_str();
        if lex.lang == Language::English
            && m.start() == end
            && matches!(&*result, [.., det, dot] if dot.raw == "." && dot.space
                && (det.has("DT") || det.has("PRP$")))
            && raw.bytes().all(|b| b.is_ascii_digit())
        {
            // A leading decimal point after a determiner belongs to the
            // quantity, not a sentence terminator or a new cardinal.
            let decimal = result.last_mut().unwrap();
            decimal.end = m.end();
            decimal.raw = &text[decimal.start..m.end()];
            decimal.lower = decimal.raw.to_owned();
            decimal.readings = vec![Reading {
                lemma: decimal.raw.to_owned(),
                pos: "CD".into(),
            }];
            end = m.end();
            continue;
        }
        if raw.starts_with(['\'', '`']) && raw.contains("..") {
            result.push(Token {
                raw,
                lower: raw.to_lowercase(),
                start: m.start(),
                end: m.end(),
                space: m.start() > end,
                ignore_spelling: true,
                readings: vec![Reading {
                    lemma: raw.into(),
                    pos: "_IS_CODE".into(),
                }],
                ..Default::default()
            });
            end = m.end();
            continue;
        }
        if lex.lang == Language::English {
            if let Some(verb) = raw.strip_suffix("'d").or_else(|| raw.strip_suffix("’d")) {
                // A literary contracted participle is not the auxiliary
                // in "she'd". Require an actual verb, a recent perfect
                // auxiliary and a matching inflected dictionary form.
                if result
                    .iter()
                    .rev()
                    .take(4)
                    .take_while(|w| w.raw.starts_with(char::is_alphabetic))
                    .any(|w| {
                        matches!(w.lower.as_str(), "have" | "has" | "had")
                            || verb.len() >= 2
                                && verb.bytes().all(|b| b.is_ascii_uppercase())
                                && w.readings
                                    .iter()
                                    .any(|r| r.lemma == "be" && r.pos.starts_with("VB"))
                    })
                {
                    let base = lex.analyze(verb);
                    if !base
                        .iter()
                        .any(|r| r.pos.starts_with("PRP") || r.pos == "MD")
                    {
                        let readings: Vec<_> = [format!("{verb}ed"), format!("{verb}d")]
                            .into_iter()
                            .flat_map(|word| lex.analyze(&word))
                            .filter(|p| {
                                p.pos == "VBN"
                                    && base.iter().any(|b| b.pos == "VB" && b.lemma == p.lemma)
                            })
                            .collect();
                        if !readings.is_empty() {
                            result.push(Token {
                                raw,
                                lower: raw.to_lowercase(),
                                readings,
                                start: m.start(),
                                end: m.end(),
                                space: m.start() > end,
                                ..Default::default()
                            });
                            end = m.end();
                            continue;
                        }
                    }
                }
            }
        }
        if split && lex.lang == Language::English {
            // Only a real auxiliary contracts with n't. In a malformed
            // contraction keep the apostrophe as a separate XML token.
            if let Some((head, tail)) = raw.rsplit_once(['\'', '’']) {
                if tail.eq_ignore_ascii_case("t")
                    && !matches!(
                        head.to_ascii_lowercase().as_str(),
                        "ain"
                            | "aren"
                            | "can"
                            | "couldn"
                            | "daren"
                            | "didn"
                            | "doesn"
                            | "don"
                            | "hadn"
                            | "hasn"
                            | "haven"
                            | "isn"
                            | "mayn"
                            | "mightn"
                            | "mustn"
                            | "needn"
                            | "shan"
                            | "shouldn"
                            | "wasn"
                            | "weren"
                            | "won"
                            | "wouldn"
                    )
                {
                    let start = m.start();
                    let quote = start + head.len();
                    let cut = m.end() - tail.len();
                    for (s, e) in [(start, quote), (quote, cut), (cut, m.end())] {
                        let raw = &text[s..e];
                        result.push(Token {
                            raw,
                            lower: raw.to_lowercase(),
                            start: s,
                            end: e,
                            space: s > end,
                            readings: lex.analyze(raw),
                            ..Default::default()
                        });
                        end = e;
                    }
                    continue;
                }
            }
            if let Some((head, tail, analyses)) = contraction(raw) {
                let cut = m.start() + head.len();
                let base = match head.to_ascii_lowercase().as_str() {
                    "ca" if tail.starts_with(['n', 'N']) => "can",
                    "wo" if tail.starts_with(['n', 'N']) => "will",
                    "sha" if tail.starts_with(['n', 'N']) => "shall",
                    _ => head,
                };
                result.push(Token {
                    raw: head,
                    lower: head.to_lowercase(),
                    start: m.start(),
                    end: cut,
                    space: m.start() > end,
                    readings: lex.analyze(base),
                    ..Default::default()
                });
                result.push(Token {
                    raw: tail,
                    lower: tail.to_lowercase().replace('’', "'"),
                    start: cut,
                    end: m.end(),
                    readings: analyses
                        .iter()
                        .map(|&(lemma, pos)| Reading {
                            lemma: lemma.into(),
                            pos: pos.into(),
                        })
                        .collect(),
                    ..Default::default()
                });
                end = m.end();
                continue;
            }
        }
        let readings = cache
            .entry(raw)
            .or_insert_with(|| {
                if raw.len() > 1 && (raw.contains(['@', '.']) || raw.contains("://")) {
                    vec![Reading {
                        lemma: raw.to_owned(),
                        pos: if raw.contains('@') {
                            "_IS_EMAIL"
                        } else {
                            "_IS_URL"
                        }
                        .into(),
                    }]
                } else {
                    lex.analyze(raw)
                }
            })
            .clone();
        if lex.lang == Language::English
            && m.start() == end
            && groups::measure(&result, raw, &readings)
        {
            result.pop(); // hyphen
            let quantity = result.last_mut().unwrap();
            quantity.raw = &text[quantity.start..m.end()];
            quantity.lower = quantity.raw.to_lowercase();
            quantity.end = m.end();
            // A compound is not a cardinal. Leave its lexical roles to
            // context rules, rather than copying the unit's noun reading.
            quantity.readings.clear();
            // Some compounds also name the bearer of the property.
            // Confirm the productive noun model with a spelled-out count.
            if raw.contains('-')
                && lex
                    .analyze(&format!("one-{raw}"))
                    .iter()
                    .any(|r| r.pos == "NN")
            {
                quantity.readings.push(Reading {
                    lemma: quantity.raw.to_owned(),
                    pos: "NN".to_owned(),
                });
            }
            end = m.end();
            continue;
        }
        result.push(Token {
            raw,
            lower: raw.to_lowercase(),
            start: m.start(),
            end: m.end(),
            space: m.start() > end,
            readings,
            ..Default::default()
        });
        end = m.end();
    }
    let mut first = true;
    for i in 0..result.len() {
        let t = &result[i];
        let p = i.checked_sub(1).map(|j| &result[j]);
        let n = result.get(i + 1);
        let paragraph =
            n.is_none_or(|n| text[t.end..n.start].bytes().filter(|&b| b == b'\n').count() >= 2);
        let continuation = n.is_some_and(|n| {
            matches!(n.raw, "!" | "?" | "." | "…" | "»" | "”" | "\"" | ")" | "]") && !n.space
        });
        let abbreviation = t.raw == "."
            && !t.space
            && p.zip(n).is_some_and(|(p, n)| {
                (number(p)
                    && !n.space
                    && (number(n)
                        || lex.lang == Language::English
                            && n.raw
                                .split_once('-')
                                .is_some_and(|(x, _)| x.bytes().all(|b| b.is_ascii_digit()))))
                    || (p.raw.chars().count() == 1
                        && p.raw.starts_with(char::is_uppercase)
                        && n.raw.starts_with(char::is_uppercase)
                        && p.raw != "I"
                        && (lex.lang != Language::English || !sentence::new_subject(n)))
                    || match lex.lang {
                        Language::English => {
                            matches!(
                                p.lower.as_str(),
                                "mr" | "mrs" | "ms" | "dr" | "prof" | "st" | "rev" | "sr" | "jr"
                            ) || sentence::internal_dot(&result, i)
                                || groups::abbreviation(&result[..i], n)
                                || groups::rate_dot(&result, i)
                                || evidence::identifier_dot(&result, i)
                                || file_suffix(p, n)
                        }
                        Language::Russian => {
                            matches!(
                                p.lower.as_str(),
                                "ул" | "им"
                                    | "стр"
                                    | "рис"
                                    | "см"
                                    | "гл"
                                    | "проф"
                                    | "акад"
                                    | "тов"
                            ) || (p.lower == "г"
                                && n.raw.starts_with(char::is_uppercase)
                                && i.checked_sub(2).is_none_or(|j| !number(&result[j])))
                        }
                        Language::Text => false,
                    }
            });
        let terminal = matches!(t.raw, "." | "!" | "?" | "…")
            && !abbreviation
            && !(t.raw == "." && lex.lang == Language::English && sentence::dot_label(&result, i))
            && !(t.raw == "!" && lex.lang == Language::English && sentence::brand_mark(&result, i))
            && !(t.raw == "!"
                && lex.lang == Language::English
                && text[t.start..].starts_with("!--")
                && p.is_some_and(|p| p.raw == "<" && !t.space))
            || matches!(t.raw, "»" | "”" | "\"" | ")" | "]")
                && p.is_some_and(|p| matches!(p.raw, "." | "!" | "?" | "…"));
        let attribution = terminal
            && lex.lang == Language::English
            && matches!(t.raw, "”" | "\"")
            && p.is_some_and(|p| matches!(p.raw, "!" | "?" | "…"))
            && n.is_some_and(|n| n.space && n.raw.starts_with(char::is_lowercase))
            && (speech_tag(&result[i + 1..]) || sentence::quoted_subject(&result, i));
        let last = paragraph || (terminal && !continuation && !attribution);
        result[i].first = first;
        result[i].last = last;
        first = last;
    }
    for i in 0..result.len() {
        let (left, tail) = result.split_at_mut(i);
        let (t, right) = tail.split_first_mut().unwrap();
        if lex.lang == Language::English
            && t.lower == "let"
            && (t.first
                || left.last().is_some_and(|p| {
                    matches!(p.raw, "," | ";" | ":")
                        || matches!(p.lower.as_str(), "and" | "so" | "but") && p.has("CC")
                }))
            && clauses::hortative(right)
        {
            t.prefer(|s| s == "VBP");
            continue;
        }
        let p = left.last().filter(|_| !t.first);
        let n = right.first().filter(|_| !t.last);
        let prev = p.map_or("", |p| p.lower.as_str());
        match lex.lang {
            Language::English => {
                if number(t) {
                    t.readings.push(Reading {
                        lemma: t.raw.into(),
                        pos: "CD".into(),
                    });
                } else if t.raw.chars().all(|c| c.is_ascii_punctuation()) {
                    for pos in [t.raw, "PCT"] {
                        t.readings.push(Reading {
                            lemma: t.raw.into(),
                            pos: pos.into(),
                        });
                    }
                } else if let Some(j) = groups::modal_subject(left, t, right) {
                    t.prefer(|s| s == "NNS");
                    right[j].prefer(|s| s == "VB");
                } else if prev == "'d"
                    && p.is_some_and(|w| !w.first && w.has("MD"))
                    && left[left.len() - 2].has("PRP_S")
                    && !t.has("VBN")
                    && n.is_some_and(|w| w.has("TO"))
                    && right
                        .get(1)
                        .is_some_and(|w| !w.first && w.readings.iter().any(|r| r.pos == "VB"))
                {
                    // A contracted modal followed by a bare verb and
                    // an infinitival complement, not a past perfect.
                    t.prefer(|s| s == "VB");
                } else if t.first
                    && t.lower == "have"
                    && matches!(&*right, [det, noun, ..] if !det.first && !noun.first
                        && matches!(det.lower.as_str(), "a" | "an")
                        && noun.has("NN") && !noun.has("NNS")
                        && (!noun.has("VB") || right.get(2).is_some_and(|end| !end.first
                            && matches!(end.raw, "." | "!" | "," | ";"))))
                {
                    t.prefer(|s| s == "VB");
                } else if t.lower == "'s" && !t.space && !t.first && groups::possessive(left, right)
                {
                    t.prefer(|s| s == "POS");
                } else if prev == "'s"
                    && p.is_some_and(|p| p.has("POS") && !p.has("VB"))
                    && t.has("VBN")
                    && t.has("VBD")
                    && !t.has("NNP")
                    && n.is_some_and(|w| w.has("NN") && !w.has("IN"))
                {
                    // With a resolved possessive, the participle in
                    // "one's borrowed coat" modifies a noun. A finite
                    // past reading would make the owner look plural.
                    t.prefer(|s| s == "VBN" || s.starts_with("JJ"));
                } else if prev == "the"
                    && t.has("JJR")
                    && n.is_some_and(|w| matches!(w.raw, "." | "!" | "?"))
                    && matches!(&*left, [.., first, degree, comma, det] if !det.first && !comma.first
                        && !degree.first && comma.raw == "," && first.lower == "the"
                        && (degree.has("JJR") || degree.has("RBR")))
                {
                    // Parallel elliptical comparatives ("the sooner, the better").
                    t.prefer(|s| s == "JJR");
                } else if prev == "the" && t.has("JJS") && !t.has("NN") {
                    groups::partitive(t, right);
                } else if t.has("PDT")
                    && t.has("PRP")
                    && n.is_some_and(|w| w.has("CD") && !w.has("PRP") || number(w))
                {
                    // "all four" is a single quantified group, not an
                    // appositive pronoun following another noun phrase.
                    t.prefer(|s| matches!(s, "DT" | "PDT"));
                } else if t.has("IN") && groups::place_modifier(t, right) {
                    t.prefer(|s| s == "IN");
                    right[0].prefer(|s| s == "JJ");
                } else if groups::modal_adverb(left, t)
                    && n.is_some_and(|w| w.readings.iter().any(|r| r.pos == "VB"))
                {
                    t.prefer(|s| matches!(s, "VB" | "VBP" | "RB"));
                } else if !t.first
                    && t.readings.iter().any(|r| r.pos == "VB")
                    && p.is_some_and(|w| groups::modal_adverb(&left[..left.len() - 1], w))
                {
                    t.prefer(|s| s == "VB");
                } else if t.has("NN")
                    && matches!(&*right, [by, again, ..] if !by.first && !again.first
                    && by.lower == "by" && again.lower == t.lower && again.has("NN"))
                {
                    t.prefer(|s| s.starts_with("NN"));
                } else if (prev == "you"
                    && p.is_some_and(|p| p.first)
                    && t.has("NNS")
                    && n.is_some_and(|w| w.has("VBP")))
                    || clauses::apposition(p, t, right)
                {
                    t.prefer(|s| s == "NNS");
                } else if matches!(prev, "this" | "each" | "either" | "neither")
                    && t.has("NNS")
                    && t.has("VBZ")
                    && n.is_some_and(|w| w.has("MD"))
                    && matches!(&*left, [.., wh, det] if !det.first && wh.has("WP"))
                {
                    // In "what each makes will ..." an embedded clause
                    // closes before the matrix modal.
                    t.prefer(|s| s == "VBZ");
                } else if t.has("CC")
                    && p.is_some_and(|p| p.raw.len() == 1 && p.raw.starts_with(char::is_uppercase))
                    && n.is_some_and(|n| n.raw.len() == 1 && n.raw.starts_with(char::is_uppercase))
                {
                    t.prefer(|s| s == "CC");
                } else if p.is_some_and(|p| p.has("PRP_S") && !p.first)
                    && left.len() >= 2
                    && matches!(
                        left[left.len() - 2].lower.as_str(),
                        "is" | "are" | "was" | "were" | "am"
                    )
                    && (t.has("JJ") || t.has("RB") || t.has("IN"))
                {
                    // After an inverted copula, "right", "back" and
                    // "like" may be complements, not finite verbs.
                    t.prefer(|tag| tag.starts_with("JJ") || tag.starts_with("RB") || tag == "IN");
                } else if prev == "n't"
                    && p.is_some_and(|t| !t.first)
                    && left.len() >= 2
                    && matches!(left[left.len() - 2].lower.as_str(), "do" | "does" | "did")
                    && n.is_some_and(|o| o.has("PRP_O"))
                {
                    // A lexical verb takes the object after negative do.
                    t.prefer(|tag| tag == "VB");
                } else if prev == "it" && t.lower == "worth" && n.is_some_and(|n| n.has("VBG")) {
                    // In the predicate "worth doing", neither "worth"
                    // nor the participle is the head of a possessive NP.
                    t.prefer(|tag| tag == "JJ");
                } else if prev == "worth"
                    && t.has("VBG")
                    && left.len() >= 2
                    && p.is_some_and(|w| !w.first && w.has("JJ"))
                    && left[left.len() - 2].lower == "it"
                {
                    t.prefer(|tag| tag == "VBG");
                } else if p
                    .zip(n)
                    .is_some_and(|(p, n)| nominals::counted_acronym(p, t, n))
                {
                    t.prefer(|tag| tag == "NN:U");
                    right[0].prefer(|tag| tag == "NNS");
                } else if matches!(prev, "are" | "were")
                    && t.has("NNP")
                    && t.has("NN:")
                    && t.raw.len() > 1
                    && t.raw.bytes().all(|b| b.is_ascii_uppercase())
                    && n.is_some_and(|n| n.has("NN") && !n.has("NNP"))
                {
                    t.prefer(|tag| tag.starts_with("NN:"));
                } else if prev == "it"
                    && p.is_some_and(|p| p.first)
                    && t.has("NN")
                    && !t.has("VBZ")
                    && !t.has("RB")
                    && !t.has("JJ")
                    && n.is_some_and(|n| {
                        matches!(
                            n.lower.as_str(),
                            "is" | "are" | "was" | "were" | "has" | "had" | "will" | "can"
                        )
                    })
                {
                    // "It surface was ..." has a nominal head before
                    // the finite predicate, unlike "It will surface".
                    t.prefer(|tag| tag.starts_with("NN"));
                } else if t.first
                    && t.lower == "besides"
                    && n.is_some_and(|s| !s.last && s.has("PRP_S"))
                    && right.get(1).is_some_and(|v| {
                        v.has("MD") || v.has("VBP") || v.has("VBZ") || v.has("VBD")
                    })
                {
                    // With a full subject + predicate, this introduces a
                    // clause, unlike the preposition in "besides him".
                    t.original = Some(std::mem::replace(
                        &mut t.readings,
                        vec![Reading {
                            lemma: t.lower.clone(),
                            pos: "RB".into(),
                        }],
                    ));
                } else if p.is_some_and(|p| {
                    p.readings.iter().any(|r| {
                        r.pos.starts_with("VB")
                            && matches!(
                                r.lemma.as_str(),
                                "want" | "like" | "love" | "need" | "hope" | "try"
                            )
                    })
                }) && t.has("VB")
                    && n.is_some_and(|n| {
                        // An object or destination distinguishes a bare
                        // infinitive from "need help" or "want test results".
                        matches!(
                            n.lower.as_str(),
                            "it" | "me"
                                | "them"
                                | "him"
                                | "her"
                                | "us"
                                | "you"
                                | "a"
                                | "an"
                                | "the"
                                | "my"
                                | "your"
                                | "our"
                                | "their"
                        ) || n.lower == "to"
                            && matches!(
                                t.lower.as_str(),
                                "go" | "come" | "talk" | "listen" | "return"
                            )
                    })
                {
                    t.prefer(|s| s == "VB");
                } else if t.lower == "you"
                    && p.is_some_and(|p| p.has("VBG") || p.has("VBD") || p.has("VBN"))
                    && !matches!(prev, "did" | "had" | "were")
                    && n.is_some_and(|n| n.has("VBZ") || n.has("RB"))
                {
                    t.prefer(|tag| tag.starts_with("PRP_O"));
                } else if (prev == "of" && t.has("NNS")
                    || n.is_some_and(|n| n.lower == "of") && p.is_some_and(|p| p.has("DT")))
                    && t.has("NN")
                {
                    t.prefer(|tag| tag.starts_with("NN"));
                } else if matches!(t.lower.as_str(), "are" | "am" | "is" | "was" | "were")
                    && p.is_some_and(|p| {
                        p.has("NN") || p.has("PRP") || p.has("WP")
                        // In an existential construction "are" is not
                        // an area unit. Otherwise it can start a chunk
                        // with "no" as its nominal head.
                        || p.has("EX") && n.is_some_and(|det| det.lower=="no")
                    })
                    && !matches!(prev, "one" | "square" | "per")
                {
                    t.prefer(|tag| matches!(tag, "VBP" | "VBZ" | "VBD"));
                } else if p.is_some_and(|w| w.has("PRP$"))
                    && t.has("NN:U")
                    && t.has("VBG")
                    && matches!(&*right, [aux, neg, verb, ..] if !aux.first && aux.has("MD")
                        && neg.lower == "n't" && !neg.space && !verb.first && verb.has("VB"))
                {
                    // A possessive gerund is the subject of a negative modal.
                    t.prefer(|s| s.starts_with("NN"));
                } else if prev == "this"
                    && t.has("NN:UN")
                    && t.has("JJ")
                    && matches!(&*left, [.., verb, det] if !det.first && verb.lower == "does")
                    && matches!(&*right, [verb, det, ..] if !verb.first && !det.first
                        && verb.readings.iter().any(|r| r.pos == "VB") && det.has("DT"))
                {
                    // "Does this design contain any ...?" needs a head.
                    t.prefer(|s| s.starts_with("NN"));
                } else if prev == "this"
                    && t.has("RBS")
                    && matches!(&*right, [verb, det, ..] if !verb.first && !det.first
                        && verb.has("VBZ") && det.has("DT"))
                {
                    t.prefer(|s| s == "RBS");
                } else if prev == "this"
                    && t.has("VBZ")
                    && t.has("NNS")
                    && matches!(&*right, [object, link, det, ..] if !object.first && !link.first
                        && !det.first && object.has("NN:U") && !object.has("NNS")
                        && link.has("IN") && det.has("DT"))
                {
                    // The demonstrative is a subject before a finite verb
                    // with a mass-noun object ("This gives water to the ...").
                    t.prefer(|s| s == "VBZ");
                    right[0].prefer(|s| s.starts_with("NN"));
                } else if matches!(prev, "this" | "these" | "those")
                    && (prev == "this" && t.has("VBZ")
                        || prev != "this"
                            && (t.has("VBP") || t.has("VB") && !t.has("VBZ") && !t.has("VBD")))
                    && (prev == "this" && t.lower == "does" && n.is_some_and(|o| o.lower == "not")
                        || n.is_some_and(|o| {
                            o.has("PRP_O")
                                || o.has("PRP$")
                                || matches!(o.lower.as_str(), "a" | "an" | "the")
                        })
                        || (p.is_some_and(|p| !p.first)
                            && left.len() >= 2
                            && n.is_none_or(|o| matches!(o.raw, "." | "?" | "!"))
                            && matches!(
                                left[left.len() - 2].lower.as_str(),
                                "do" | "did"
                                    | "will"
                                    | "would"
                                    | "can"
                                    | "could"
                                    | "should"
                                    | "hope"
                                    | "that"
                            )))
                {
                    // A demonstrative followed by a predicate and a
                    // direct object is the subject, not a determiner.
                    t.prefer(|s| matches!(s, "VB" | "VBZ" | "VBP"));
                } else if matches!(
                    prev,
                    "a" | "an"
                        | "the"
                        | "this"
                        | "these"
                        | "each"
                        | "my"
                        | "our"
                        | "your"
                        | "their"
                ) {
                    t.prefer(|s| {
                        s.starts_with("NN")
                            || s.starts_with("JJ")
                            || matches!(s, "VBG" | "VBN" | "RB" | "CD")
                    });
                } else if prev == "to" && reference_label(left, t, right) {
                    t.prefer(|s| s.starts_with("NN"));
                } else if prev == "to" && groups::named_destination(t, right) {
                    t.prefer(|s| s == "NNP");
                } else if prev == "to"
                    && t.readings.iter().any(|r| r.pos == "VB")
                    && matches!(&*right, [conj, verb, object, ..] if !conj.first && !verb.first && !object.first
                        && matches!(conj.lower.as_str(), "and" | "or")
                        && verb.readings.iter().any(|r| r.pos == "VB")
                        && (object.has("DT") || object.has("TO") || object.has("PRP_O")))
                {
                    // A shared infinitive marker governs the second verb as
                    // well. Keep both bare readings available to filterall.
                    t.prefer(|s| matches!(s, "VB" | "VBP"));
                    right[1].prefer(|s| matches!(s, "VB" | "VBP"));
                } else if prev == "to"
                    && t.has("NNP")
                    && t.raw.starts_with(char::is_uppercase)
                    && n.is_some_and(|next| next.lower == "'s" && !next.space)
                    && right
                        .get(1)
                        .is_some_and(|head| !head.first && (head.has("NN") || head.has("JJ")))
                {
                    // The possessive owner of a destination is a name,
                    // not a namesake infinitive governed by "to".
                    t.prefer(|tag| tag.starts_with("NNP"));
                } else if matches!(
                    prev,
                    "could"
                        | "would"
                        | "should"
                        | "must"
                        | "might"
                        | "will"
                        | "shall"
                        | "can"
                        | "to"
                ) && p.is_some_and(|p| p.has("MD") || p.has("TO"))
                {
                    if !t.readings.iter().any(|r| r.pos == "VB")
                        && t.has("VBZ")
                        && p.is_some_and(|p| !p.first && p.has("MD"))
                        && left.len() >= 2
                        && left[left.len() - 2].has("PRP_S")
                    {
                        t.prefer(|s| s == "VBZ");
                    } else {
                        t.prefer(|s| s == "VB");
                    }
                } else if subjects::negative_inversion(left, t, right) {
                    t.prefer(|s| s.starts_with("NN"));
                } else if p.is_some_and(|p| p.has("RB") && !p.first)
                    && left.len() >= 2
                    && left[left.len() - 2].has("MD")
                    && !left[left.len() - 2].last
                {
                    t.prefer(|tag| tag == "VB");
                } else if matches!(prev, "i" | "we" | "you" | "they" | "he" | "she" | "it")
                    && !groups::possible_complement(left, t)
                {
                    t.prefer(|s| s.starts_with("VB") || s == "MD");
                }
            }
            Language::Russian => {
                if matches!(
                    t.lower.as_str(),
                    "тел" | "им" | "ул" | "стр" | "гл" | "рис" | "проф"
                ) && n.is_some_and(|n| n.raw == "." && !n.space)
                {
                    t.original = Some(std::mem::replace(
                        &mut t.readings,
                        vec![Reading {
                            lemma: t.lower.clone(),
                            pos: "ABR".into(),
                        }],
                    ));
                } else if t.has("ADJ:Posit:")
                    && t.has("NN:")
                    && t.readings
                        .iter()
                        .any(|r| r.pos.starts_with("ADJ:Posit:") && r.pos.ends_with(":V"))
                    && p.is_some_and(|v| {
                        v.readings
                            .iter()
                            .any(|r| r.pos.starts_with("VB:") && r.pos.contains(":TRANS:"))
                    })
                    && n.is_some_and(|noun| {
                        noun.readings
                            .iter()
                            .any(|r| r.pos.starts_with("NN:") && r.pos.ends_with(":Sin:V"))
                            && !noun.has("VB:")
                            && !noun.has("ADJ:")
                    })
                {
                    // A substantivised neuter adjective is also a noun in
                    // the dictionary. Before an accusative object keep its
                    // adjectival readings available for agreement.
                    t.prefer(|tag| tag.starts_with("ADJ:Posit:"));
                } else if prev == "как"
                    && matches!(t.lower.as_str(), "следует" | "попало")
                    && n.is_some_and(|n| n.has("VB:Past") || n.has("VB:Real"))
                {
                    t.original = Some(std::mem::replace(
                        &mut t.readings,
                        vec![Reading {
                            lemma: t.lower.clone(),
                            pos: "ADV".into(),
                        }],
                    ));
                } else if matches!(
                    prev,
                    "из" | "без"
                        | "для"
                        | "около"
                        | "после"
                        | "от"
                        | "возле"
                        | "до"
                        | "вместо"
                        | "к"
                        | "ко"
                ) {
                    let suffix = if matches!(prev, "к" | "ко") {
                        ":D"
                    } else {
                        ":R"
                    };
                    t.prefer(|s| {
                        s.ends_with(suffix)
                            && ["NN:", "ADJ:", "PT:", "PNN:"]
                                .iter()
                                .any(|a| s.starts_with(a))
                    });
                } else if matches!(
                    prev,
                    "они" | "мы" | "вы" | "я" | "ты" | "он" | "она" | "оно"
                ) && n.is_some_and(|n| n.has("VB:INF"))
                {
                    t.prefer(|s| s.starts_with("VB:"));
                }
            }
            Language::Text => {}
        }
    }
    if lex.lang == Language::English {
        clauses::disambiguate(&mut result);
        control::disambiguate(&mut result);
        subjects::disambiguate(&mut result);
        nominals::disambiguate(&mut result);
        evidence::disambiguate(&mut result);
        relations::disambiguate(&mut result);
        frames::disambiguate(&mut result);
        scope::disambiguate(&mut result);
    }
    if with_chunks {
        chunks(&mut result, lex.lang);
        groups::annotate(&mut result, lex.lang);
    }
    result
}

// A filename is still three tokens for context rules. Only a known
// suffix touching the stem can prevent the period ending a sentence.
fn file_suffix(stem: &Token, suffix: &Token) -> bool {
    !suffix.space
        && stem.raw.ends_with(char::is_alphanumeric)
        && matches!(
            suffix.lower.as_str(),
            "txt"
                | "ai"
                | "eps"
                | "psd"
                | "tiff"
                | "webp"
                | "pdf"
                | "csv"
                | "json"
                | "xml"
                | "yaml"
                | "yml"
                | "htm"
                | "html"
                | "css"
                | "php"
                | "js"
                | "ts"
                | "py"
                | "rb"
                | "rs"
                | "sh"
                | "docx"
                | "xlsx"
                | "zip"
                | "png"
                | "jpg"
                | "jpeg"
                | "svg"
        )
}

// A numbered cross-reference after a preposition, not a to-infinitive
// ("look to Figure A.2" vs "try to figure it out").
fn reference_label(left: &[Token], label: &Token, right: &[Token]) -> bool {
    label.has("NN")
        && label.raw.starts_with(char::is_uppercase)
        && matches!(
            label.lower.as_str(),
            "figure" | "table" | "section" | "chapter" | "appendix"
        )
        && matches!(left, [.., verb, to] if !to.first && verb.readings.iter().any(|r|
            r.pos.starts_with("VB") && matches!(r.lemma.as_str(),"refer" | "look" | "turn")))
        && matches!(right, [id, ..] if !id.first && id.space &&
            (number(id) || id.raw.len()==1 && id.raw.starts_with(char::is_uppercase)))
}

fn speech_tag(rest: &[Token]) -> bool {
    let is_reporting = |t: &Token| {
        t.readings.iter().any(|r| {
            matches!(r.pos.as_str(), "VBD" | "VBZ" | "VBP")
                && matches!(
                    r.lemma.as_str(),
                    "say"
                        | "ask"
                        | "reply"
                        | "whisper"
                        | "mutter"
                        | "shout"
                        | "cry"
                        | "answer"
                        | "call"
                        | "add"
                        | "exclaim"
                        | "wonder"
                        | "insist"
                        | "repeat"
                        | "demand"
                        | "suggest"
                )
        })
    };
    match rest {
        [s, v, ..] if s.has("PRP_S") => is_reporting(v),
        [v, s, ..] if s.has("NNP") || s.has("PRP") || s.has("DT") => is_reporting(v),
        _ => false,
    }
}

type Analysis = (&'static str, &'static str);
fn contraction(raw: &str) -> Option<(&str, &str, &'static [Analysis])> {
    let apostrophe = raw.rfind(['\'', '’'])?;
    let left = &raw[..apostrophe];
    let rest = raw[apostrophe..]
        .chars()
        .skip(1)
        .collect::<String>()
        .to_ascii_lowercase();
    let mut cut = apostrophe;
    let readings: &[Analysis] = match rest.as_str() {
        "t" if left.ends_with(['n', 'N']) => {
            cut -= 1;
            &[("not", "RB")]
        }
        "m" => &[("be", "VBP")],
        "re" => &[("be", "VBP")],
        "ll" => &[("will", "MD")],
        "ve" => &[("have", "VBP")],
        "d" => &[("would", "MD"), ("have", "VBD")],
        "s" => &[("be", "VBZ"), ("have", "VBZ"), ("'s", "POS")],
        _ => return None,
    };
    (cut > 0).then_some((&raw[..cut], &raw[cut..], readings))
}

fn number(t: &Token) -> bool {
    t.raw.chars().all(|c| c.is_numeric())
}

// A deterministic shallow chunker, not a statistical parser. A one-word NP
// is both its own start and head; I is assigned only to non-initial words.
fn chunks(ts: &mut [Token], lang: Language) {
    if lang == Language::Text {
        return;
    }
    let mut i = 0;
    while i < ts.len() {
        let t = &ts[i];
        let ru = lang == Language::Russian;
        // In "three times as much" the number and multiplier modify
        // a comparison, not the subject's number. Keep the normal noun
        // reading in "two times to choose from", including after "there is".
        if !ru
            && t.has("CD")
            && matches!(&ts[i..], [_, times, degree, ..]
                if !times.first && !degree.first && times.lower == "times"
                    && (matches!(degree.lower.as_str(), "as" | "more" | "less")
                        || degree.has("JJR") || degree.has("RBR")))
        {
            ts[i].chunks.push("B-ADVP");
            ts[i + 1].chunks.push("I-ADVP");
            i += 2;
            continue;
        }
        let separated_predicate = !ru
            && !t.first
            && t.has("VBP")
            && i >= 2
            && !ts[i - 1].first
            && ts[i - 1].has("RB")
            && ts[i - 1].readings.iter().all(|r| r.pos == "RB")
            && ts[i - 2].has("NNS")
            && ts[i - 2].chunks.contains(&"E-NP-plural")
            && ts.get(i + 1).is_some_and(|n| !n.first && n.has("DT"));
        let name_predicate = !ru
            && !t.first
            && t.has("VBZ")
            && ts[i - 1].readings.is_empty()
            && ts[i - 1].raw.starts_with(char::is_uppercase)
            && ts.get(i + 1).is_some_and(|n| !n.first && n.has("PRP_O"));
        let finite_after_subject = name_predicate
            || separated_predicate
            || !ru
            && !t.first
            // Ambiguous modals (can, will) are not the lexical head:
            // the following infinitive still starts its own verb group.
            && !t.has("MD")
            && (t.has("VBZ") || t.has("VBP"))
            && (ts[i - 1].has("NNP") && !t.raw.starts_with(char::is_uppercase)
                    && !ts.get(i + 1).is_some_and(|n| n.has("VBZ") || n.has("VBD") || n.has("VBP"))
                || ts[i - 1].has("PRP")
                || ts.get(i + 1).is_some_and(|n| n.has("DT") || n.has("PRP")))
            && ts[i - 1].chunks.iter().any(|tag| tag.starts_with("E-NP"));
        if !ru
            && !finite_after_subject
            && (t.first
                || !ts[i - 1].chunks.iter().any(|tag| tag.starts_with("E-NP"))
                || !groups::predicate(ts, i))
            && (t.has("NN")
                || t.has("JJ")
                || t.has("DT")
                || t.has("PRP")
                || t.has("CD")
                || groups::compound_modifier(ts, i, i))
        {
            let mut head =
                nominals::possessive(&ts[..i], &ts[i..]).or_else(|| relations::nominal_head(ts, i));
            let limit = if head.is_some() { 0 } else { 32 };
            for (k, t) in ts[i..].iter().take(limit).enumerate() {
                if k > 0 && t.first {
                    break;
                }
                if k == 3 && i > 0 && subjects::opening_location(&ts[i - 1..]) {
                    break;
                }
                if t.has("PRP") && !t.has("PRP$") {
                    // A floating quantifier after its subject ("they all
                    // returned") cannot introduce a new modified noun.
                    if k == 0
                        && t.has("DT")
                        && (t.first || !ts[i - 1].chunks.iter().any(|c| c.starts_with("E-NP")))
                        && ts.get(i + 1).is_some_and(|n| !n.first && n.has("JJ"))
                    {
                        continue;
                    }
                    if k == 0 {
                        head = Some(i)
                    }
                    break;
                }
                if head.is_none() && groups::compound_modifier(ts, i, i + k) {
                    continue;
                }
                // In a counted plural NP the number is a modifier, not a
                // singular head, even if it also has a noun reading.
                if t.has("CD") {
                    if let Some(offset) = groups::counted_plural(&ts[i + k + 1..]) {
                        head = Some(i + k + 1 + offset);
                        break;
                    }
                }
                if t.has("NN") {
                    if head.is_some()
                        && t.has("IN")
                        && !t.has("VB")
                        && !t.has("JJ")
                        && ts.get(i + k + 1).is_some_and(|n| {
                            !n.first && (n.has("CD") || n.has("NN") || n.has("VBG") || n.has("DT"))
                        })
                    {
                        break;
                    }
                    if k > 0 && head.is_some() && groups::predicate(ts, i + k) {
                        break;
                    }
                    if k > 0
                        && (t.has("VBZ") || t.has("VBP"))
                        && head.is_some()
                        && !(matches!(ts[i].lower.as_str(), "a" | "an")
                            && t.has("NNS")
                            && ts
                                .get(i + k + 1)
                                .is_none_or(|n| n.has("PCT") || n.has("CC")))
                        && !(t.has("NNS")
                            && ts
                                .get(i + k + 1)
                                .is_some_and(|n| n.has("IN") || n.has("VBP") || n.has("VBZ")))
                    {
                        break;
                    }
                    head = Some(i + k);
                } else if !(t.has("JJ") || t.has("CD") || k == 0 && (t.has("DT") || t.has("PRP$")))
                {
                    break;
                }
            }
            if let Some(h) = head.map(|h| partitives::head(ts, i, h)) {
                let h = genitive_head(ts, i, h);
                let plural = ts[h].has("NNS")
                    || ts[h].has("NNPS")
                    || matches!(ts[h].lower.as_str(), "we" | "they" | "us" | "them");
                let (begin, inside, end) = if plural {
                    ("B-NP-plural", "I-NP-plural", "E-NP-plural")
                } else {
                    ("B-NP-singular", "I-NP-singular", "E-NP-singular")
                };
                ts[i].chunks.push(begin);
                for tok in &mut ts[i + 1..h + 1] {
                    tok.chunks.push(inside)
                }
                ts[h].chunks.push(end);
                i = h + 1;
                continue;
            }
        }
        let previous = if i == 0 || t.first {
            None
        } else {
            ts[i - 1].chunks.last().copied()
        };
        // A postpositive Russian participle can govern an oblique phrase.
        // Stop before the finite predicate or punctuation, never carry
        // this tentative group into the next sentence.
        if ru && t.has("PT:") && !t.has("VB:") {
            ts[i].chunks.push("B-ADJP");
            i += 1;
            while let Some(next) = ts.get_mut(i) {
                if next.first
                    || next.has("VB:")
                    || next
                        .readings
                        .iter()
                        .any(|r| r.pos.starts_with("NN:") && r.pos.ends_with(":Nom"))
                    || next.has("CONJ")
                    || next.lower == "не"
                    || !next.raw.starts_with(char::is_alphabetic)
                {
                    break;
                }
                next.chunks.push("I-ADJP");
                i += 1;
            }
            continue;
        }
        // Keep the infinitival link inside a verb chain. "To" before a
        // nominal, including a possessive, still starts a preposition.
        let infinitival = !ru
            && t.has("TO")
            && matches!(previous, Some("B-VP" | "I-VP"))
            && ts.get(i + 1).is_some_and(|n| {
                !n.first && !n.has("NN") && n.readings.iter().any(|r| r.pos == "VB")
            });
        let tag = if t.has("VB")
            || infinitival
            || t.has("MD")
            || ru && t.lower == "не" && ts.get(i + 1).is_some_and(|n| n.has("VB:"))
        {
            if matches!(previous, Some("B-VP" | "I-VP")) {
                "I-VP"
            } else {
                "B-VP"
            }
        } else if t.has("ADJ:") || t.has("JJ") {
            if matches!(previous, Some("B-ADJP" | "I-ADJP")) && !ts[i - 1].has("ADJ:MPR:") {
                "I-ADJP"
            } else {
                "B-ADJP"
            }
        } else if t.has("RB") || t.has("ADV") {
            "B-ADVP"
        } else if t.has("RP") {
            "B-PRT"
        } else if !ru
            && matches!(
                t.lower.as_str(),
                "because" | "although" | "if" | "unless" | "while"
            )
        {
            "B-SBAR"
        } else if t.has("IN") || t.has("PREP") || t.has("TO") {
            "B-PP"
        } else {
            "O"
        };
        ts[i].chunks.push(tag);
        i += 1;
    }
}

// In "a students' rights committee" the plural is the owner, not
// the number-bearing head. Keep the apostrophe as a separate token:
// a detached quote or a dangling possessive cannot license a new head.
fn genitive_head(ts: &[Token], start: usize, owner: usize) -> usize {
    let [mark, rest @ ..] = &ts[owner + 1..] else {
        return owner;
    };
    if !matches!(ts[start].lower.as_str(), "a" | "an")
        || !(ts[owner].has("NNS") || ts[owner].has("NNPS"))
        || !ts[owner].lower.ends_with('s')
        || mark.first
        || mark.space
        || !matches!(mark.raw, "'" | "’")
    {
        return owner;
    }
    for (i, word) in rest.iter().take(3).enumerate() {
        if word.first || !word.space || word.has("IN") || word.has("MD") {
            break;
        }
        if word
            .readings
            .iter()
            .any(|r| matches!(r.pos.as_str(), "NN" | "NN:UN"))
            && !word.has("NNS")
            && (word.last
                || rest.get(i + 1).is_some_and(|n| {
                    n.has("PCT") || n.has("IN") || n.has("CC") || n.has("VBZ") || n.has("VBD")
                }))
        {
            return owner + 2 + i;
        }
        if !word.has("JJ") && !word.has("NN") {
            break;
        }
    }
    owner
}

// Only XML sees the zero-width sentence anchors.
pub(crate) fn anchored<'a>(tokens: Vec<Token<'a>>) -> Vec<Token<'a>> {
    let mut result = Vec::with_capacity(tokens.len());
    append_anchored(&mut result, tokens);
    result
}

pub(crate) fn append_anchored<'a>(
    result: &mut Vec<Token<'a>>,
    tokens: impl IntoIterator<Item = Token<'a>>,
) {
    for t in tokens {
        if t.first {
            result.push(Token {
                start: t.start,
                end: t.start,
                readings: vec![Reading {
                    lemma: String::new(),
                    pos: "SENT_START".into(),
                }],
                ..Default::default()
            });
        }
        result.push(t);
    }
}
