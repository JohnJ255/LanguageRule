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
    // A plausible corruption of an installed name must not disappear.
    // Check swaps and doubling using the existing case-sensitive index,
    // without a second edit search across either dictionary.
    pub(in crate::checker) fn likely_typo(&self, word: &str) -> bool {
        if !(5..=40).contains(&word.len())
            || !word.is_ascii()
            || !name_case(word, false)
            || self.roles(word) != 0
        {
            return false;
        }
        let mut bytes = word.as_bytes().to_vec();
        for i in 1..bytes.len() {
            if bytes[i - 1] == bytes[i] {
                let mut shorter = word.to_owned();
                shorter.remove(i);
                if self.roles(&shorter) & super::GLOBAL != 0 {
                    return true;
                }
            } else {
                bytes.swap(i - 1, i);
                let hit = self.roles(std::str::from_utf8(&bytes).unwrap()) & super::GLOBAL != 0;
                bytes.swap(i - 1, i);
                if hit {
                    return true;
                }
            }
        }
        false
    }

    pub(super) fn foreign_label(
        &self,
        text: &str,
        ts: &[Token],
        i: usize,
        choices: &[String],
        role: u8,
    ) -> bool {
        let t = &ts[i];
        if !choices.is_empty() {
            return false;
        }
        if role != 0
            && ts.get(i + 1).is_some_and(|n| {
                spaced(text, &ts[i..=i + 1])
                    && (1..=4).contains(&n.raw.len())
                    && n.raw.bytes().all(|b| b.is_ascii_digit())
            })
        {
            return true;
        }
        if i >= 2
            && role != 0
            && ts[i - 1].raw == "в"
            && spaced(text, &ts[i - 2..=i])
            && noun_in(
                &ts[i - 2],
                &["запись", "данные", "список", "карточка", "заметка"],
            )
        {
            return true;
        }
        if i > 0
            && noun_in(&ts[i - 1], &["пользователь", "участник", "администратор"])
            && t.raw.len() >= 5
            && spaced(text, &ts[i - 1..=i])
            && ts.get(i + 1).is_some_and(|v| {
                spaced(text, &ts[i..=i + 1]) && (v.has("VB:") || matches!(v.raw, "был" | "была"))
            })
        {
            return true;
        }
        // A Latin name defined by a group of artists or bands.
        t.raw.len() >= 7
            && matches!(&ts[i+1..],[dash,one,of,..]
            if matches!(dash.raw,"-"|"—"|"–") && matches!(one.raw,"одна"|"один") && of.raw=="из")
            && (i + 4..ts.len().min(i + 8)).any(|j| {
                spaced(text, &ts[i..=j])
                    && noun_in(&ts[j], &["группа", "коллектив", "исполнитель", "ансамбль"])
            })
    }

    // Delimit the entire work title; do not whitelist quoted prose or
    // arbitrary translations. The initial and final components must be
    // title-cased and an independent dictionary witness is required.
    pub(super) fn work_title(
        &self,
        text: &str,
        ts: &[Token],
        i: usize,
        choices: &[String],
    ) -> bool {
        let Some(o) = (i.saturating_sub(8)..i)
            .rev()
            .find(|&k| matches!(ts[k].raw, "«" | "„" | "“" | "\""))
        else {
            return false;
        };
        if o == 0
            || !spaced(text, &ts[o - 1..=o])
            || !noun_in(
                &ts[o - 1],
                &[
                    "игра",
                    "фильм",
                    "сериал",
                    "группа",
                    "книга",
                    "альбом",
                    "песня",
                    "роман",
                ],
            )
        {
            return false;
        }
        let mut known = false;
        let mut capitals = 0;
        let mut linker = false;
        for j in o + 1..ts.len().min(o + 10) {
            let w = &ts[j];
            if matches!(
                (ts[o].raw, w.raw),
                ("«", "»") | ("„", "“") | ("“", "”") | ("\"", "\"")
            ) {
                return j > i
                    && ts[j - 1].end == w.start
                    && capitals >= 2
                    && known
                    && !linker
                    && (choices.is_empty()
                        || self.roles(ts[i].raw) != 0 && super::sound(&ts[i], choices, false));
            }
            if (j == o + 1 && w.start != ts[o].end) || (j > o + 1 && !spaced(text, &ts[j - 1..=j]))
            {
                return false;
            }
            if !linker
                && capitals > 0
                && matches!(w.raw, "of" | "and" | "the" | "in" | "for" | "to")
            {
                linker = true;
            } else if (3..=32).contains(&w.raw.len()) && name_case(w.raw, false) {
                known |= self.roles(w.raw) != 0;
                capitals += 1;
                linker = false;
            } else {
                return false;
            }
        }
        false
    }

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
        // Instrumental is licensed by the verb, not a bare preposition.
        // Match the *entire* consonant-final lemma, including a doubled
        // consonant when present. Never trim a repeated letter.
        let companion = i >= 2
            && prev.is_some_and(|p| p.raw == "с")
            && spaced(text, &ts[i - 2..=i])
            && ts[i - 2].readings.iter().any(|r| {
                r.pos.starts_with("VB:")
                    && matches!(
                        r.lemma.as_str(),
                        "беседовать"
                            | "поговорить"
                            | "разговаривать"
                            | "дружить"
                            | "спорить"
                            | "ссориться"
                            | "подружиться"
                            | "встретиться"
                            | "встречаться"
                            | "знакомиться"
                            | "познакомиться"
                    )
            });
        if companion {
            if let Some(stem) = t
                .raw
                .strip_suffix("ом")
                .filter(|s| s.ends_with(|c| "бвгджзклмнпрстфхцчшщ".contains(c)))
            {
                let plain = stem.to_lowercase();
                // Stressed э has distinct e/a transliterations. Require
                // repeated independent evidence for the full given name.
                if [plain.clone(), plain.replace('э', "а")]
                    .into_iter()
                    .any(|s| {
                        roman(&s).is_some_and(|key| {
                            self.roles(&key) & (FIRST | REPEATED) == (FIRST | REPEATED)
                        })
                    })
                    && super::sound(t, choices, false)
                {
                    return true;
                }
            }
        }
        // Japanese name-final -shi/-chi corresponds to си/ти in
        // Russian. Restrict it to a reported speaker with a matching
        // given-name component in more than one independent phrase.
        if prev.is_some_and(|p| {
            p.readings.iter().any(|r| {
                r.pos.starts_with("VB:")
                    && matches!(
                        r.lemma.as_str(),
                        "говорить"
                            | "сказать"
                            | "ответить"
                            | "спросить"
                            | "добавить"
                            | "пояснить"
                    )
            })
        }) && ts
            .get(i + 1)
            .is_some_and(|n| n.start == t.end && matches!(n.raw, "." | "," | ":" | "!" | "?"))
            && roman(t.raw).is_some_and(|r| {
                ["si", "ti"].iter().zip(["shi", "chi"]).any(|(&a, b)| {
                    r.strip_suffix(a).is_some_and(|stem| {
                        self.roles(&format!("{stem}{b}")) & (FIRST | REPEATED) == (FIRST | REPEATED)
                    })
                })
            })
            && super::sound(t, choices, false)
        {
            return true;
        }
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
