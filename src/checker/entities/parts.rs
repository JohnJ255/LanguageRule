//! A compact, case-sensitive index built from the installed phrase lists.
//! A component is evidence for a role, not a new standalone spelling.
//! Grammar examples and the document being checked are never indexed.
use super::{locative, name_anchor, name_case, near, noun_in, predicate, spaced, title_before};
use crate::{Language, Token};
use std::{collections::BTreeMap, fs, io, path::Path};

const FIRST: u8 = 1;
const LAST: u8 = 2;
const PLACE: u8 = 4;
const GLOBAL: u8 = 8;
const PAIR: u8 = 16;
const REPEATED: u8 = 32;
const MIDDLE: u8 = 64;

#[derive(Default)]
pub(in crate::checker) struct NameParts {
    // UTF-8 arena and start offsets, not hashes. A collision must never
    // turn an unknown spelling into a valid one.
    words: String,
    slots: Vec<Slot>,
}

struct Slot {
    start: u32,
    len: u16,
    flags: u8,
}

impl NameParts {
    pub(in crate::checker) fn load(root: &Path, lang: Language) -> io::Result<Self> {
        let dir = root.join("en");
        // The global list is installed under en/ for historical reasons.
        // Do not make a stand-alone Russian pack depend on English data.
        let global = dir.join("spelling_global.txt");
        if lang == Language::Russian && !global.try_exists()? {
            return Ok(Self::default());
        }
        let global = fs::read_to_string(global)?;
        let mut sources = vec![global];
        if lang == Language::English {
            sources.push(fs::read_to_string(dir.join("multiwords.txt"))?);
            sources.push(fs::read_to_string(dir.join("specific_case.txt"))?);
        }
        Self::build(&sources)
    }

    fn build(sources: &[String]) -> io::Result<Self> {
        let mut table = BTreeMap::new();
        for (source, data) in sources.iter().enumerate() {
            for line in data.lines() {
                let row = line
                    .trim_start_matches('\u{feff}')
                    .split('#')
                    .next()
                    .unwrap()
                    .trim();
                let (value, tag) = row.split_once('\t').unwrap_or((row, ""));
                if source == 1 && tag.trim() != "NNP" {
                    continue;
                }
                let mut insert = |key, role| {
                    let (flags, witness) = table.entry(key).or_insert((0, value));
                    // A repeat across two input files is not independent
                    // evidence for using the component by itself.
                    if role & (FIRST | LAST | MIDDLE) != 0 {
                        if *flags & (FIRST | LAST | MIDDLE) == 0 {
                            *witness = value;
                        } else if *witness != value {
                            *flags |= REPEATED;
                        }
                    }
                    *flags |= role;
                };
                let name = |s: &str| (3..=40).contains(&s.chars().count()) && name_case(s, false);
                let mut words = value.split(' ');
                let Some(a) = words.next() else { continue };
                let Some(b) = words.next() else {
                    if source == 0 && name(a) {
                        insert(a, GLOBAL);
                    }
                    continue;
                };
                let Some(c) = words.next() else {
                    if name(a) && name(b) {
                        insert(value, PAIR);
                        if matches!(
                            b,
                            "River"
                                | "Valley"
                                | "Island"
                                | "Bay"
                                | "Creek"
                                | "County"
                                | "City"
                                | "Lake"
                                | "Province"
                                | "Mountains"
                                | "Strait"
                                | "Falls"
                                | "Peninsula"
                        ) {
                            insert(a, PLACE);
                        } else if matches!(a, "Mount" | "Lake" | "Port" | "Cape" | "Fort" | "River")
                        {
                            insert(b, PLACE);
                        } else {
                            insert(a, FIRST);
                            insert(b, LAST);
                        }
                    }
                    continue;
                };
                if words.next().is_some() {
                    continue;
                }
                if b == "of"
                    && matches!(
                        a,
                        "Republic"
                            | "State"
                            | "City"
                            | "University"
                            | "Gulf"
                            | "Bay"
                            | "Kingdom"
                            | "Province"
                            | "Island"
                    )
                    && name(c)
                {
                    insert(c, PLACE);
                } else if name(a) && (b, c) == ("National", "Park") {
                    insert(a, PLACE);
                } else if name(c) && a.ends_with('.') && b.ends_with('.') {
                    insert(c, LAST);
                } else if name(a) && name(b) && name(c) {
                    insert(a, FIRST);
                    insert(b, MIDDLE);
                    insert(c, LAST);
                }
            }
        }
        let mut index = Self::default();
        index
            .words
            .reserve_exact(table.keys().map(|k| k.len()).sum());
        index.slots.reserve_exact(table.len());
        for (name, (flags, _)) in table {
            index.slots.push(Slot {
                start: u32::try_from(index.words.len())
                    .map_err(|_| io::Error::other("name index too large"))?,
                len: u16::try_from(name.len()).map_err(|_| io::Error::other("name too long"))?,
                flags,
            });
            index.words.push_str(name);
        }
        Ok(index)
    }

    fn roles(&self, word: &str) -> u8 {
        self.slots
            .binary_search_by(|slot| {
                let start = slot.start as usize;
                self.words[start..start + slot.len as usize].cmp(word)
            })
            .map_or(0, |i| self.slots[i].flags)
    }

    pub(in crate::checker) fn protects(
        &self,
        text: &str,
        ts: &[Token],
        i: usize,
        ru: bool,
        choices: &[String],
    ) -> bool {
        let t = &ts[i];
        if !t.raw.starts_with(char::is_uppercase) || !(3..=40).contains(&t.raw.chars().count()) {
            return false;
        }
        let prev = i
            .checked_sub(1)
            .filter(|&j| spaced(text, &ts[j..=i]))
            .map(|j| &ts[j]);
        let next = ts.get(i + 1).filter(|_| spaced(text, &ts[i..=i + 1]));
        if ru && name_case(t.raw, true) {
            return self.russian(text, ts, i, prev, next, choices);
        }
        if !name_case(t.raw, false) {
            return false;
        }
        let role = self.roles(t.raw);
        if ru {
            // Accept an exact Latin single from the global list only
            // inside Russian syntax. In particular do not licence
            // arbitrary Latin words or mixed-script spellings.
            let context = prev.into_iter().chain(next).any(|p| {
                p.lower.starts_with(|c| matches!(c, 'а'..='я' | 'ё'))
                    && !p.original_readings().is_empty()
            });
            return choices.is_empty()
                && (role & GLOBAL != 0 && context
                    || prev.is_some_and(|p| {
                        p.raw == "ОС" && role != 0
                            || noun_in(p, &["клавиша", "кнопка"])
                                && matches!(
                                    t.raw,
                                    "Shift"
                                        | "Ctrl"
                                        | "Alt"
                                        | "Tab"
                                        | "Esc"
                                        | "Enter"
                                        | "Backspace"
                                        | "Delete"
                                        | "Insert"
                                        | "Home"
                                        | "End"
                                )
                    }));
        }
        // An exact two-word proper name can be missing from both
        // single-word dictionaries. Never cross a line or punctuation.
        if prev.is_some_and(|p| {
            name_case(p.raw, false) && self.roles(&text[p.start..t.end]) & PAIR != 0
        }) || next.is_some_and(|n| {
            name_case(n.raw, false) && self.roles(&text[t.start..n.end]) & PAIR != 0
        }) {
            return true;
        }
        if role == 0 || !t.original_readings().is_empty() {
            return false;
        }
        let place = role & PLACE != 0 && prev.is_some_and(locative);
        let full = role & FIRST != 0 && next.is_some_and(|p| name_anchor(p, false))
            || role & LAST != 0
                && prev.is_some_and(|p| name_anchor(p, false) || title_before(p, None, false));
        // Singletons need a distinct grammatical cue: a given name in a
        // personal complement or a repeated component as finite subject.
        let person = role & FIRST != 0
            && prev.is_some_and(|p| {
                p.raw == "with"
                    || p.readings.iter().any(|r| {
                        r.pos.starts_with("VB")
                            && matches!(
                                r.lemma.as_str(),
                                "invite"
                                    | "ask"
                                    | "call"
                                    | "thank"
                                    | "meet"
                                    | "greet"
                                    | "take"
                                    | "tell"
                                    | "join"
                            )
                    })
            });
        let subject =
            role & REPEATED != 0 && role & (FIRST | LAST) != 0 && next.is_some_and(predicate);
        (place || full || person || subject) && sound(t, choices, role & REPEATED != 0)
    }

    fn russian(
        &self,
        text: &str,
        ts: &[Token],
        i: usize,
        prev: Option<&Token>,
        next: Option<&Token>,
        choices: &[String],
    ) -> bool {
        let t = &ts[i];
        if !t.original_readings().is_empty() || t.raw.chars().count() < 4 {
            return false;
        }
        // A borrowed pair is substantially stronger evidence than a
        // guessed Cyrillic transliteration. Require an exact occurrence
        // of BOTH names, in order, in the global list.
        if prev.is_some_and(|p| {
            self.roman_pair(
                p,
                t,
                i >= 2 && spaced(text, &ts[i - 2..=i]) && author(&ts[i - 2]),
            )
        }) || next.is_some_and(|n| self.roman_pair(t, n, prev.is_some_and(author)))
        {
            return sound(t, choices, false);
        }
        let introduction = prev.is_some_and(|p| p.lower == "я" && p.first)
            && ts
                .get(i + 1)
                .is_some_and(|p| p.raw == "," && p.start == t.end)
            && ts.get(i + 2).is_some_and(|p| {
                matches!(p.raw, "ваш" | "ваша" | "твой" | "твоя")
                    && spaced(text, &ts[i + 1..=i + 2])
            });
        let subject = prev.is_some_and(|p| title_before(p, None, true) || name_anchor(p, true))
            && next.is_some_and(|n| n.has("VB:"));
        let described = ts
            .get(i + 1)
            .is_some_and(|p| matches!(p.raw, "—" | "–" | "-") && spaced(text, &ts[i..=i + 1]))
            && ts.get(i + 2).is_some_and(|p| {
                p.readings
                    .iter()
                    .any(|r| r.pos.starts_with("NN:Anim:") && r.pos.ends_with(":Sin:Nom"))
                    && spaced(text, &ts[i + 1..=i + 2])
            });
        if !(introduction || subject || described) {
            return false;
        }
        roman(t.raw).is_some_and(|name| {
            let role = self.roles(&name);
            role & LAST != 0 && sound(t, choices, role & REPEATED != 0)
        })
    }

    fn roman_pair(&self, first: &Token, last: &Token, genitive: bool) -> bool {
        if ![first, last]
            .iter()
            .all(|w| name_case(w.raw, true) && (4..=40).contains(&w.raw.chars().count()))
        {
            return false;
        }
        let Some(given) = roman(first.raw) else {
            return false;
        };
        if self.roles(&given) & FIRST == 0 {
            return false;
        }
        let pair = |s: &str| {
            roman(s).is_some_and(|surname| self.roles(&format!("{given} {surname}")) & PAIR != 0)
        };
        pair(last.raw)
            || genitive
                && last
                    .raw
                    .strip_suffix('ы')
                    .is_some_and(|s| pair(&format!("{s}а")))
    }
}

fn author(t: &Token) -> bool {
    noun_in(
        t,
        &[
            "роман",
            "статья",
            "книга",
            "поэзия",
            "рассказ",
            "картина",
            "музыка",
            "песня",
            "произведение",
            "выставка",
            "пьеса",
            "фильм",
            "перевод",
        ],
    )
}

#[test]
fn role_witnesses_are_case_sensitive_unique_and_proper() {
    let index = NameParts::build(&[
        "Rétina\nRétina Trevan\nTeren Nelorian\nDelnora Lake\n".into(),
        "Rétina Trevan\tNNP # duplicate\nVarda Lavia\tJJ\nÉvianne Nelorian\tNNP\n".into(),
        "Republic of Darovenna\n".into(),
    ])
    .unwrap();
    assert_eq!(index.roles("Rétina"), FIRST | GLOBAL);
    assert_eq!(index.roles("Trevan"), LAST);
    assert_eq!(index.roles("Rétina Trevan"), PAIR);
    assert_eq!(index.roles("Nelorian"), LAST | REPEATED);
    assert_eq!(index.roles("Delnora"), PLACE);
    assert_eq!(index.roles("Darovenna"), PLACE);
    for word in [
        "Retina",
        "rétina",
        "Rétin",
        "Rétina Treva",
        "Varda",
        "Lavia",
    ] {
        assert_eq!(index.roles(word), 0, "{word}");
    }
    assert_eq!(roman("Вёрнин"), None);
}

// Deliberately partial script bridge. It is used only to query the
// phrase index; never for arbitrary words, generating suggestions or
// relaxing е/ё distinctions. Handle full digraphs before their prefix.
fn roman(word: &str) -> Option<String> {
    let lower = word.to_lowercase();
    let mut rest = lower.as_str();
    let mut result = String::new();
    while !rest.is_empty() {
        if rest == "гоф" {
            result.push_str("hof");
            break;
        }
        if let Some((piece, latin)) = [
            ("дзи", "ji"),
            ("дзава", "zawa"),
            ("дза", "za"),
            ("ава", "awa"),
        ]
        .into_iter()
        .find(|(p, _)| rest.starts_with(p))
        {
            result.push_str(latin);
            rest = &rest[piece.len()..];
            continue;
        }
        let c = rest.chars().next()?;
        result.push_str(match c {
            'а' => "a",
            'б' => "b",
            'в' => "v",
            'г' => "g",
            'д' => "d",
            'е' | 'э' => "e",
            'ж' => "zh",
            'з' => "z",
            'и' | 'й' => "i",
            'к' => "k",
            'л' => "l",
            'м' => "m",
            'н' => "n",
            'о' => "o",
            'п' => "p",
            'р' => "r",
            'с' => "s",
            'т' => "t",
            'у' => "u",
            'ф' => "f",
            'х' => "h",
            'ц' => "ts",
            'ч' => "ch",
            'ш' => "sh",
            'ю' => "yu",
            'я' => "ya",
            _ => return None,
        });
        rest = &rest[c.len_utf8()..];
    }
    result.get_mut(..1)?.make_ascii_uppercase();
    Some(result)
}

fn sound(t: &Token, choices: &[String], repeated: bool) -> bool {
    let lower: Vec<_> = t.lower.chars().collect();
    choices.iter().all(|s| {
        if !near(&lower, s) || s.contains(' ') {
            return true;
        }
        let other = s.to_lowercase();
        let len = other.chars().count();
        if lower.len() == len {
            // A substitution is compatible with an attested alternative
            // name; an adjacent swap is not.
            return lower
                .iter()
                .copied()
                .zip(other.chars())
                .filter(|(a, b)| a != b)
                .count()
                == 1;
        }
        // A variant is credible only with two distinct dictionary
        // witnesses. Never permit an internal omission or a doubled
        // letter. A shorter competing form needs alternatives too.
        repeated
            && lower.len() >= 5
            && (other.starts_with(&t.lower)
                && other.chars().next_back() != t.lower.chars().next_back()
                || len < lower.len()
                    && !lower.windows(2).any(|pair| pair[0] == pair[1])
                    && (t.lower.starts_with(&other)
                        || choices
                            .iter()
                            .filter(|s| !s.contains(' ') && near(&lower, s))
                            .take(3)
                            .count()
                            == 3))
    })
}
