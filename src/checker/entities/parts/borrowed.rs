//! Explicit language switches and inflected foreign names in Russian.
//! Never silence an entire phrase just because it contains Latin letters.
use super::{
    name_case, near, noun_in, roman, spaced, title_before, Lexicon, NameParts, Speller, Token,
    FIRST, LAST, REPEATED,
};

// A word used as an example needs a matched pair of quotes and a
// language cue. A free quotation, or a product name, is not enough.
pub(super) fn language_example(text: &str, ts: &[Token], i: usize, choices: &[String]) -> bool {
    let t = &ts[i];
    if !t
        .raw
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphabetic)
        || t.raw.len() > 40
        || !t.raw.bytes().all(|b| b.is_ascii_alphabetic())
    {
        return false;
    }
    if t.raw == "C" {
        let suffix = &text[t.end..];
        return (suffix.starts_with('#') || suffix.starts_with("++"))
            && (ts[i.saturating_sub(5)..i]
                .iter()
                .rev()
                .take_while(|n| !n.last && !text[n.end..t.start].contains(['\r', '\n']))
                .any(|n| noun_in(n, &["язык", "компилятор", "программист"]))
                || ts[i + 1..]
                    .iter()
                    .take(5)
                    .take_while(|n| !n.first && !text[t.end..n.start].contains(['\r', '\n']))
                    .any(|n| noun_in(n, &["язык", "компилятор"])));
    }
    if !choices.is_empty() || t.raw.len() < 2 || i == 0 || i + 1 >= ts.len() {
        return false;
    }
    if t.raw.starts_with(char::is_uppercase) && expansion(text, ts, i) {
        return true;
    }
    let (open, close) = (&ts[i - 1], &ts[i + 1]);
    if open.end != t.start
        || t.end != close.start
        || !matches!(
            (open.raw, close.raw),
            ("«", "»") | ("„", "“") | ("“", "”") | ("\"", "\"")
        )
    {
        return false;
    }
    let left = &ts[i.saturating_sub(6)..i - 1];
    let right = &ts[i + 2..(i + 7).min(ts.len())];
    let signal = |x: &Token| {
        x.readings.iter().any(|r| {
            matches!(
                r.lemma.as_str(),
                "переводить"
                    | "перевести"
                    | "переводиться"
                    | "перевод"
                    | "английский"
                    | "немецкий"
                    | "итальянский"
                    | "французский"
                    | "испанский"
                    | "латинский"
                    | "иностранный"
                    | "португальский"
                    | "польский"
                    | "голландский"
            )
        })
    };
    let context = left
        .iter()
        .rev()
        .take_while(|n| !n.last && !text[n.end..open.start].contains(['\n', '\r']))
        .chain(
            right
                .iter()
                .take_while(|n| !n.first && !text[close.end..n.start].contains(['\n', '\r'])),
        );
    context.into_iter().any(signal)
        && (left.last().is_some_and(|p| {
            noun_in(
                p,
                &[
                    "слово",
                    "глагол",
                    "существительное",
                    "прилагательное",
                    "перевод",
                ],
            ) && spaced(text, &ts[i - 2..i])
        }) || right
            .first()
            .is_some_and(|n| n.raw == "," || n.raw == "—" || signal(n)))
}

// Expanded initials may omit short intervening words. The whole bounded
// span must be a title with all the initials in order. Match only the
// parenthesized expansion; text after its closing delimiter remains visible.
fn expansion(text: &str, ts: &[Token], i: usize) -> bool {
    let Some(open) = (i.saturating_sub(10)..i).rev().find(|&p| ts[p].raw == "(") else {
        return false;
    };
    let Some(acronym) = open.checked_sub(1).map(|j| &ts[j]) else {
        return false;
    };
    if !(3..=8).contains(&acronym.raw.len())
        || !acronym.raw.bytes().all(|b| b.is_ascii_uppercase())
        || text.get(acronym.end..ts[open].start) != Some(" ")
        || ts[open].end != ts[open + 1].start
    {
        return false;
    }
    let mut initials = acronym.raw.bytes().peekable();
    for (j, w) in ts.iter().enumerate().skip(open + 1).take(11) {
        if w.raw == ")" {
            return j > i && initials.next().is_none() && ts[j - 1].end == w.start;
        }
        if (j > open + 1 && !spaced(text, &ts[j - 1..=j]))
            || !w.raw.is_ascii()
            || !name_case(w.raw, false)
        {
            return false;
        }
        if initials.peek().copied() == w.raw.bytes().next() {
            initials.next();
        } else if w.raw.len() > 4 || initials.peek().is_none() {
            return false;
        }
    }
    false
}

// The speller may only store a dotted place name in the nominative,
// whereas the tagger has all cases under е. Validate the exact inflection
// against that paradigm AND the dotted stem against case-sensitive spelling.
pub(super) fn dotted_stem(lex: &Lexicon, speller: &Speller, t: &Token) -> bool {
    if !t.lower.contains('ё') || t.lower.matches('ё').count() != 1 {
        return false;
    }
    let plain = t.raw.replace('Ё', "Е").replace('ё', "е");
    let lower = t.lower.replace('ё', "е");
    if !speller.accepts(&plain) || speller.forbidden(&plain) {
        return false;
    }
    lex.analyze(&lower).iter().any(|r| {
        let n = r.lemma.len();
        if !r.pos.starts_with("NN:Inanim:Masc:Sin:")
            || r.lemma.chars().count() < 4
            || !lower
                .strip_prefix(&r.lemma)
                .is_some_and(|tail| matches!(tail, "а" | "у" | "ом" | "е"))
        {
            return false;
        }
        // All characters here are Cyrillic and е/ё have the same byte width.
        let stem = &t.raw[..n];
        stem.contains(['Ё', 'ё'])
            && !speller.forbidden(stem)
            && speller.accepts(stem)
            && !speller.accepts(&t.lower[..n])
    })
}

impl NameParts {
    // A single name is usable only in a personal slot. The script bridge
    // looks up a whole component; no matching by prefix, sound or distance.
    pub(super) fn borrowed_name(
        &self,
        text: &str,
        ts: &[Token],
        i: usize,
        lex: &Lexicon,
        choices: &[String],
    ) -> bool {
        let t = &ts[i];
        if !t.original_readings().is_empty() || t.raw.chars().count() < 4 {
            return false;
        }
        let prev = i
            .checked_sub(1)
            .filter(|&j| spaced(text, &ts[j..=i]))
            .map(|j| &ts[j]);
        let next = ts.get(i + 1).filter(|_| spaced(text, &ts[i..=i + 1]));
        let titled = prev.is_some_and(|p| {
            title_before(p, None, true)
                || noun_in(
                    p,
                    &["мистер", "мисс", "миссис", "месье", "герр", "сеньор", "пан"],
                )
        });
        let eponym = prev.is_some_and(|p| {
            noun_in(
                p,
                &[
                    "закон",
                    "теорема",
                    "правило",
                    "парадокс",
                    "формула",
                    "принцип",
                    "метод",
                ],
            )
        });
        let introduced = prev.is_some_and(|p| p.raw == "зовут");
        let subject =
            next.is_some_and(|v| v.has("VB:Past:") || v.has("VB:Real:") || v.has("VB:Fut:"));
        let object = prev.is_some_and(|v| {
            v.readings.iter().any(|r| {
                r.pos.starts_with("VB:")
                    && matches!(
                        r.lemma.as_str(),
                        "увидеть"
                            | "видеть"
                            | "встретить"
                            | "обвинить"
                            | "навестить"
                            | "пригласить"
                            | "позвать"
                            | "спросить"
                            | "звать"
                            | "поблагодарить"
                            | "приветствовать"
                    )
            })
        });
        let comparison = i >= 2
            && prev.is_some_and(|p| p.raw == "на")
            && matches!(ts[i - 2].lower.as_str(), "похож" | "похожа" | "похожи")
            && spaced(text, &ts[i - 2..=i]);
        if !(titled || eponym || introduced || subject || object || comparison) {
            return false;
        }
        let instrumental =
            titled && prev.is_some_and(|p| p.readings.iter().any(|r| r.pos.ends_with(":Sin:T")));
        let base = if instrumental {
            t.raw.strip_suffix("ом").unwrap_or(t.raw)
        } else {
            t.raw
        };
        let declined = if object || comparison {
            t.raw.strip_suffix('у').map(|stem| format!("{stem}а"))
        } else {
            None
        };
        let query = |word: &str| {
            let direct = roman(word).map_or(0, |s| self.roles(&s));
            if direct & (FIRST | LAST) != 0 {
                return direct;
            }
            // English r-coloured vowels and a final -phy are alternative
            // transliterations, not blanket substitutions in the document.
            let lower = word.to_lowercase();
            if !lower.contains("ёр") && !lower.contains("ер") {
                return 0;
            }
            let alt = lower.replace("ёр", "ур").replace("ер", "ур");
            roman(&alt).map_or(0, |s| {
                let key = s.strip_suffix("fi").map(|stem| format!("{stem}phy"));
                self.roles(key.as_deref().unwrap_or(&s))
            })
        };
        let role = query(base) | declined.as_deref().map_or(0, query);
        if role & (FIRST | LAST) == 0
            || (eponym || titled) && role & LAST == 0
            || role & REPEATED == 0 && !introduced
        {
            return false;
        }
        let lower = t.lower.chars().collect::<Vec<_>>();
        let strong = titled && instrumental && base != t.raw;
        choices
            .iter()
            .filter(|s| !s.contains(' ') && near(&lower, s))
            .all(|s| {
                let other = s.to_lowercase();
                if lower.len() == other.chars().count() {
                    return lower
                        .iter()
                        .copied()
                        .zip(other.chars())
                        .filter(|(a, b)| a != b)
                        .count()
                        == 1;
                }
                if lower.windows(2).any(|a| a[0] == a[1]) {
                    return false;
                }
                // Only allow competing readings of an attested surname with
                // a governing title. A single plausible edit remains visible.
                if strong && choices.len() >= 4 && other.ends_with("ом")
                    || titled
                        && subject
                        && role & LAST != 0
                        && choices.len() >= 8
                        && t.raw.ends_with(['и', 'о', 'у'])
                {
                    return true;
                }
                let readings = lex.analyze(s);
                choices.len() >= 3
                    && !readings.is_empty()
                    && readings
                        .iter()
                        .all(|r| !(r.pos.starts_with("NN:Name") || r.pos.starts_with("NN:Fam")))
            })
    }
}
