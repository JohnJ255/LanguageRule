//! Spelling is independent of tagging: a word can have a reading but be
//! prohibited in a particular spelling variant. Search the graph directly.
mod yo;

use crate::{fsa::Fsa, morphology::title, valid_word, Language};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::Path,
};

const SEARCH_BUDGET: usize = 60000;

pub struct Speller {
    lang: Language,
    dict: Option<Fsa>,
    strict_yo: Option<Fsa>,
    allowed: HashSet<String>,
    prohibited: HashSet<String>,
    pairs: Vec<(String, String)>,
    pub(crate) phrases: crate::phrases::Phrases,
}

fn words(dir: &Path, files: &[&str]) -> io::Result<HashSet<String>> {
    let mut result = HashSet::new();
    for file in files {
        for line in fs::read_to_string(dir.join(file))?.lines() {
            let word = line.split('#').next().unwrap().trim();
            if valid_word(word) {
                result.insert(word.to_string());
            }
        }
    }
    Ok(result)
}

impl Speller {
    pub(crate) fn plain(allowed: HashSet<String>) -> Self {
        Self {
            lang: Language::Text,
            dict: None,
            strict_yo: None,
            allowed,
            prohibited: HashSet::new(),
            pairs: vec![],
            phrases: Default::default(),
        }
    }
    pub(crate) fn extend(&mut self, dir: &Path) -> io::Result<()> {
        if dir.join("spelling.txt").exists() {
            self.allowed.extend(words(dir, &["spelling.txt"])?);
        }
        Ok(())
    }
    pub fn load(root: &Path, lang: Language) -> io::Result<Self> {
        let dir = root.join(lang.code()).join("hunspell");
        let base = match lang {
            Language::Russian => "ru_RU",
            Language::English => "en_US",
            Language::Text => {
                return Err(io::Error::other("use a language pack for a text lexicon"))
            }
        };
        let info = fs::read_to_string(dir.join(format!("{base}.info")))?;
        let pairs = info
            .lines()
            .find_map(|l| l.strip_prefix("fsa.dict.speller.replacement-pairs="))
            .unwrap_or_default()
            .split(',')
            .filter_map(|pair| pair.trim().split_once(' '))
            .map(|(from, to)| (from.into(), to.into()))
            .collect();
        let mut allowed = words(&dir, &["ignore.txt", "spelling.txt"])?;
        if lang == Language::English {
            allowed.extend(words(&dir, &["spelling_en-US.txt"])?);
        }
        Ok(Self {
            lang,
            phrases: if lang == Language::English {
                crate::phrases::Phrases::load(&root.join("en"))?
            } else {
                Default::default()
            },
            allowed,
            prohibited: words(&dir, &["prohibit.txt"])?,
            dict: Some(Fsa::open(&dir.join(format!("{base}.dict")))?),
            strict_yo: if lang == Language::Russian {
                Some(Fsa::open(&dir.join("ru_RU_yo.dict"))?)
            } else {
                None
            },
            pairs,
        })
    }

    pub(crate) fn frequency(&self, word: &str) -> Option<u8> {
        if self.prohibited.contains(word) {
            return None;
        }
        if self.allowed.contains(word) {
            return Some(b'A');
        }
        let key = self.lang.encode(word)?;
        self.dict
            .as_ref()?
            .suffixes(&key, b'+')
            .first()?
            .first()
            .copied()
    }

    pub(crate) fn forbidden(&self, word: &str) -> bool {
        self.prohibited.contains(word) || self.prohibited.contains(&word.to_lowercase())
    }

    pub fn accepts(&self, word: &str) -> bool {
        let lower = word.to_lowercase();
        self.frequency(word).is_some()
            || (word != lower
                && (word == title(&lower) || word == word.to_uppercase())
                && self.frequency(&lower).is_some())
    }

    pub(crate) fn closed_noun(&self, token: &crate::Token) -> bool {
        let Some((stem, head)) = crate::compounds::productive::closed_parts(&token.lower) else {
            return false;
        };
        !self.prohibited.contains(token.raw)
            && !self.prohibited.contains(&token.lower)
            && token
                .original_readings()
                .iter()
                .any(|r| crate::compounds::productive::head_tag(Language::English, &r.pos))
            && self.accepts(stem)
            && self.accepts(head)
    }

    fn in_graph(&self, graph: &Fsa, word: &str) -> bool {
        self.lang
            .encode(word)
            .is_some_and(|k| !graph.suffixes(&k, b'+').is_empty())
    }

    // A valid unaccented word can be a different lexeme ("мел"/"мёл").
    // Only suggest a single, dictionary-confirmed change. Do not fold
    // existing ё to е, and never invent an accent on an unknown name.
    pub(crate) fn missing_yo(&self, word: &str, lex: &crate::Lexicon) -> Option<String> {
        let strict = self.strict_yo.as_ref()?;
        if !word.contains(['е', 'Е']) || word.chars().count() > 128 || !self.accepts(word) {
            return None;
        }
        let present = |s: &str| self.in_graph(strict, s);
        if present(word) || present(&word.to_lowercase()) || self.allowed.contains(word) {
            return None;
        }
        let readings = lex.analyze(word);
        if readings.is_empty() {
            return None;
        }
        let mut result = None;
        for (i, c) in word.match_indices(['е', 'Е']) {
            let mut candidate = word.to_owned();
            candidate.replace_range(i..i + c.len(), if c == "е" { "ё" } else { "Ё" });
            if !present(&candidate) && !present(&candidate.to_lowercase()) {
                continue;
            }
            let tagged = lex.analyze(&candidate);
            if !readings.iter().all(|r| tagged.contains(r)) {
                continue;
            }
            if result.is_some() {
                return None;
            }
            result = Some(candidate);
        }
        result
    }

    // The context-free graph search suppresses one-letter splits when
    // there is a close neighbour. The syntax can favour an article and
    // a quantifier instead. Rank per occurrence, never in the word cache.
    pub(crate) fn article_split(
        &self,
        token: &crate::Token,
        prev: Option<&crate::Token>,
        next: Option<&crate::Token>,
    ) -> Option<String> {
        if self.lang != Language::English
            || token.last
            || token.raw != token.lower && !(token.first && token.raw == title(&token.lower))
        {
            return None;
        }
        let noun = token.lower.strip_prefix('a')?;
        let next = next?;
        let comparable =
            next.has("JJR") || next.has("RBR") || matches!(next.lower.as_str(), "more" | "less");
        let quantifier = match noun {
            "lot" => comparable || next.lower == "of",
            "bit" | "little" => comparable || next.lower == "too",
            "few" => next.has("NNS"),
            "couple" => next.lower == "of",
            _ => false,
        };
        // "will allot more time", "to allot fewer seats" are verbs.
        if !quantifier
            || next.lower != "of"
                && !token.first
                && prev.is_some_and(|p| {
                    p.has("MD")
                        || p.has("TO")
                        || p.has("PRP_S")
                        || matches!(p.lower.as_str(), "do" | "does" | "did")
                })
            || !self.accepts("a")
            || !self.accepts(noun)
        {
            return None;
        }
        let article = if token.raw.starts_with('A') { "A" } else { "a" };
        Some(format!("{article} {noun}"))
    }

    /// Optimal-string-alignment distance with adjacent transpositions.
    /// DP columns are bytes in the dictionary encoding, not document offsets.
    /// A fixed node budget bounds time on very dense prefixes.
    pub fn replacements(&self, word: &str) -> Vec<String> {
        let mut budget = SEARCH_BUDGET;
        self.suggest(word, &mut budget, true)
    }

    fn suggest(&self, word: &str, budget: &mut usize, allow_far: bool) -> Vec<String> {
        let Some(dict) = self.dict.as_ref() else {
            return vec![];
        };
        let lower = word.to_lowercase();
        let Some(key) = self.lang.encode(&lower) else {
            return vec![];
        };
        if key.len() > 48 || key.is_empty() {
            return vec![];
        }
        let initial = word
            .chars()
            .next()
            .filter(|c| c.is_uppercase())
            .and_then(|c| self.lang.encode(&c.to_string()))
            .filter(|bytes| bytes.len() == 1)
            .map(|bytes| bytes[0]);
        let mut search = Search {
            speller: self,
            key: &key,
            initial,
            budget: *budget,
            limit: 1,
            path: vec![],
            found: HashMap::new(),
        };
        let row = (0..=key.len() as u8).collect::<Vec<_>>();
        search.visit(dict, dict.root, &row, &row);
        // A dictionary pair can span multiple letters. Apply it as one
        // edit, including case-sensitive entries (e.g. proper names).
        for (from, to) in &self.pairs {
            let source = if from.starts_with(char::is_uppercase) {
                word
            } else {
                &lower
            };
            for (start, _) in source.match_indices(from) {
                let mut edited = source.to_owned();
                edited.replace_range(start..start + from.len(), to);
                if let Some(freq) = self.frequency(&edited) {
                    search.found.insert(edited, (1, Hint::Pair, 255 - freq));
                }
            }
        }
        // Expanding every common single typo to distance two floods
        // results with unrelated words. Both passes share the same budget.
        if allow_far && search.found.is_empty() && key.len() > 4 {
            search.limit = 2;
            search.visit(dict, dict.root, &row, &row);
        }
        *budget = search.budget;
        // A late vowel may follow both strokes of a doubled consonant.
        // Standard adjacent transpositions count this as two edits and
        // skip it entirely if an unrelated one-letter neighbour exists.
        // Verify the rotated spelling by one lookup; no new graph search.
        if self.lang == Language::English
            && allow_far
            && lower.len() >= 5
            && lower.bytes().all(|b| b.is_ascii_lowercase())
        {
            for (i, triple) in lower.as_bytes().windows(3).enumerate().skip(1) {
                if triple[0] != triple[1]
                    || b"aeiou".contains(&triple[0])
                    || !b"aeiou".contains(&triple[2])
                {
                    continue;
                }
                let mut candidate = lower.clone().into_bytes();
                candidate[i..i + 3].rotate_right(1);
                let candidate = String::from_utf8(candidate).expect("ASCII letters");
                if let Some(freq) = self.frequency(&candidate) {
                    // Retain a closer rival until context can break the tie.
                    let rank = (2, Hint::Transpose, 255 - freq);
                    search
                        .found
                        .entry(candidate)
                        .and_modify(|r| *r = (*r).min(rank))
                        .or_insert(rank);
                }
            }
        }
        let no_neighbor = search.found.is_empty();
        for (split, _) in lower.char_indices().skip(1) {
            let (a, b) = lower.split_at(split);
            if self.frequency(a).is_some() && self.frequency(b).is_some() {
                // A common enclitic joined to a dictionary word is a
                // one-space omission, not a last-resort arbitrary split.
                let cost = if self.lang == Language::Russian
                    && a.chars().count() >= 3
                    && matches!(b, "бы" | "ли" | "же")
                {
                    1
                } else {
                    3
                };
                if cost == 1 || no_neighbor || a.chars().count() >= 2 && b.chars().count() >= 2 {
                    search
                        .found
                        .insert(format!("{a} {b}"), (cost, Hint::Pair, 0));
                }
            }
        }
        let mut sorted: Vec<_> = search.found.into_iter().collect();
        sorted.sort_by(|(a, x), (b, y)| x.cmp(y).then(a.cmp(b)));
        if self.lang == Language::Russian && key.len() >= 4 {
            self.prefer_omission(&lower, &mut sorted);
        }
        let uppercase = word == word.to_uppercase();
        let capitalized = word.starts_with(char::is_uppercase);
        let mut seen = HashSet::new();
        sorted
            .into_iter()
            .map(|(candidate, _)| {
                if uppercase {
                    candidate.to_uppercase()
                } else if capitalized {
                    title(&candidate)
                } else {
                    candidate
                }
            })
            // Two entries can coincide after restoring case; a capitalized
            // name may also be invalid when converted to all caps.
            .filter(|s| {
                s != word
                    && seen.insert(s.clone())
                    && (!(uppercase || capitalized)
                        || s.split_whitespace()
                            .all(|part| !self.prohibited.contains(part) && self.accepts(part)))
            })
            .take(20)
            .collect()
    }

    // These productive forms are not necessarily dictionary entries.
    // Keep them separate from replacements(), used by the XML filters.
    // The bool marks tentative EN premodifiers, not stand-alone words.
    pub(crate) fn compound_choices(&self, lex: &crate::Lexicon, word: &str) -> (Vec<String>, bool) {
        let ru = self.lang == Language::Russian;
        let mut words = if ru {
            crate::compounds::corrections(lex, self, word)
        } else {
            vec![]
        };
        let mut budget = SEARCH_BUDGET;
        if words.is_empty() {
            words = self.suggest(word, &mut budget, true);
        }
        if ru && !words.is_empty() {
            let caps = word == word.to_uppercase();
            let mut seen = HashSet::new();
            words.retain_mut(|candidate| {
                if let Some(name) = crate::compounds::proper_compound(lex, self, candidate) {
                    *candidate = name;
                }
                if caps {
                    *candidate = candidate.to_uppercase();
                }
                candidate != word && seen.insert(candidate.clone())
            });
        }
        if !words.is_empty() || budget == 0 || word.chars().count() > 48 {
            return (words, false);
        }
        let Some((first, last)) = word.split_once('-') else {
            return (words, false);
        };
        if ![first, last].iter().all(|part| {
            part.chars().count() >= 3
                && part.chars().all(|c| {
                    if ru {
                        matches!(c, 'А'..='Я' | 'а'..='я' | 'Ё' | 'ё')
                    } else {
                        c.is_ascii_alphabetic()
                    }
                })
        }) {
            return (words, false);
        }
        // RU already tries tail corrections and noun inflection above.
        // Never make a Cartesian product of guesses for two unknown halves.
        let (part, left) = match (self.accepts(first), self.accepts(last)) {
            (false, true) => (first, true),
            (true, false) if !ru => (last, false),
            _ => return (words, false),
        };
        // One edit with the remaining graph budget, without splitting the
        // unknown side into two words or changing the known half.
        for value in self.suggest(part, &mut budget, false) {
            if !value.chars().all(char::is_alphabetic) {
                continue;
            }
            let choice = if left {
                format!("{value}-{last}")
            } else {
                format!("{first}-{value}")
            };
            if !self.prohibited.contains(&choice)
                && (!ru || crate::compounds::accepts(lex, &choice.to_lowercase()))
            {
                words.push(choice);
            }
        }
        (words, !ru)
    }

    // A missing interior letter leaves both boundaries intact. A suffix
    // completion is much less specific in an inflected language. Consider
    // only existing distance-one words, never another search or a split.
    fn prefer_omission(&self, key: &str, sorted: &mut [(String, Rank)]) {
        let Some((leader, (1, hint, cost))) = sorted.first() else {
            return;
        };
        if leader.contains(' ') || !key.chars().all(|c| matches!(c, 'а'..='я' | 'ё')) {
            return;
        }
        let size = key.chars().count() + 1;
        let Some(index) = sorted.iter().position(|(s, (d, h, _))| {
            *d == 1
                && *h == Hint::Other
                && s.chars().count() == size
                && s.chars().next() == key.chars().next()
                && s.chars().next_back() == key.chars().next_back()
        }) else {
            return;
        };
        let (form, (_, _, candidate_cost)) = &sorted[index];

        // Costs are inverted dictionary frequency buckets. Give insertion
        // one bucket over an ordinary edit. Keep structural evidence (e.g.
        // a swap) unless the leader is in the floor bucket and the intended
        // word is at least ten buckets higher. Never demote ё.
        if leader.contains('ё') && !form.contains('ё')
            || *hint != Hint::Other
                && (*cost != 255 - b'A' || candidate_cost.saturating_add(10) > *cost)
            || sorted[..index]
                .iter()
                .any(|(_, (_, _, c))| *candidate_cost > c.saturating_add(1))
        {
            return;
        }
        let choice = self
            .inserted_yo(key, form)
            .and_then(|accented| sorted.iter().position(|(s, _)| s == &accented))
            .unwrap_or(index);
        sorted[..=choice].rotate_right(1);
    }

    // If the inserted letter itself is е and its spelling is only
    // licensed in lenient mode, prefer an independently attested ё
    // variant. Never change an е already typed, or a valid homograph.
    fn inserted_yo(&self, key: &str, form: &str) -> Option<String> {
        let strict = self.strict_yo.as_ref()?;
        let ((offset, _), 'е') = key
            .char_indices()
            .zip(form.chars())
            .find(|((_, a), b)| a != b)?
        else {
            return None;
        };
        if self.allowed.contains(form) || self.in_graph(strict, form) {
            return None;
        }
        let mut accented = form.to_owned();
        accented.replace_range(offset..offset + 'е'.len_utf8(), "ё");
        self.in_graph(strict, &accented).then_some(accented)
    }
}

// Keep frequency as a tiebreaker *within* an evidence class. An extra
// keypress or a missing doubled letter is a more specific explanation
// than an arbitrary substitution, even when the latter is very common.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Hint {
    Pair,
    Repeat,
    Transpose,
    Other,
}

fn hint(lang: Language, key: &[u8], form: &[u8]) -> Hint {
    let i = key.iter().zip(form).take_while(|(a, b)| a == b).count();
    if key.len() != form.len() {
        let longer = if key.len() > form.len() { key } else { form };
        if i > 0 && longer[i - 1] == longer[i] {
            return Hint::Repeat;
        }
    } else if key[i..].len() >= 2 && key[i] == form[i + 1] && key[i + 1] == form[i] {
        return Hint::Transpose;
    } else if lang == Language::Russian && i < key.len() {
        // At distance one the surrounding letters are unchanged. Only
        // prefer an attested spelling, never manufacture one from sound.
        let letter = |b| lang.decode(&[b]).and_then(|s| s.chars().next());
        let prev = i.checked_sub(1).and_then(|j| letter(key[j]));
        let next = key.get(i + 1).and_then(|&b| letter(b));
        let pair = match (prev, letter(key[i]), letter(form[i]), next) {
            (Some('ж' | 'ш'), Some('ы'), Some('и'), _)
            | (Some('ч' | 'щ'), Some('я'), Some('а'), _)
            | (Some('ч' | 'щ'), Some('ю'), Some('у'), _)
            | (None, Some('з'), Some('с'), Some('б' | 'г' | 'д' | 'ж')) => true,
            (Some('с'), Some('а'), Some('я'), None) => {
                i >= 2 && matches!(letter(key[i - 2]), Some('л' | 'т' | 'м'))
            }
            _ => false,
        };
        if pair {
            return Hint::Pair;
        }
    }
    Hint::Other
}

type Rank = (u8, Hint, u8);

struct Search<'a> {
    speller: &'a Speller,
    key: &'a [u8],
    initial: Option<u8>,
    budget: usize,
    limit: u8,
    path: Vec<u8>,
    found: HashMap<String, Rank>,
}

impl Search<'_> {
    fn visit(&mut self, dict: &Fsa, node: usize, prev: &[u8], before: &[u8]) {
        let n = self.key.len();
        for edge in dict.edges(node) {
            if self.budget == 0 {
                return;
            }
            self.budget -= 1;
            let ch = edge.label;
            if ch == b'+' {
                if prev[n] <= self.limit && edge.target != 0 {
                    if let Some(word) = self.speller.lang.decode(&self.path) {
                        if !self.speller.prohibited.contains(&word) {
                            if let Some(freq) = dict.edges(edge.target).next() {
                                let hint = if prev[n] != 1 {
                                    Hint::Other
                                } else if self.initial.is_some()
                                    && self.initial == self.path.first().copied()
                                {
                                    hint(self.speller.lang, &self.key[1..], &self.path[1..])
                                } else {
                                    hint(self.speller.lang, self.key, &self.path)
                                };
                                self.found.insert(word, (prev[n], hint, 255 - freq.label));
                            }
                        }
                    }
                }
                continue;
            }
            if edge.target == 0 {
                continue;
            }
            // Lowercasing the query must not spend an edit just to
            // recover the very same capital initial in a proper name.
            let letter = if self.path.is_empty() && self.initial == Some(ch) {
                self.key[0]
            } else {
                ch
            };
            let mut row = [0u8; 49];
            row[0] = prev[0] + 1;
            let mut best = row[0];
            for j in 1..=n {
                row[j] = (prev[j] + 1)
                    .min(row[j - 1] + 1)
                    .min(prev[j - 1] + u8::from(letter != self.key[j - 1]));
                if j > 1 && ch == self.key[j - 2] && self.path.last() == Some(&self.key[j - 1]) {
                    row[j] = row[j].min(before[j - 2] + 1);
                }
                best = best.min(row[j]);
            }
            if best <= self.limit {
                self.path.push(ch);
                self.visit(dict, edge.target, &row[..=n], prev);
                self.path.pop();
            }
        }
    }
}
