//! Spelling is independent of tagging: a word can have a reading but be
//! prohibited in a particular spelling variant. Search the graph directly.
use crate::{fsa::Fsa, morphology::title, valid_word, Language};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::Path,
};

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

    fn frequency(&self, word: &str) -> Option<u8> {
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

    pub fn accepts(&self, word: &str) -> bool {
        let lower = word.to_lowercase();
        self.frequency(word).is_some()
            || (word != lower
                && (word == title(&lower) || word == word.to_uppercase())
                && self.frequency(&lower).is_some())
    }

    // A valid unaccented word can be a different lexeme ("мел"/"мёл").
    // Only suggest a single, dictionary-confirmed change. Do not fold
    // existing ё to е, and never invent an accent on an unknown name.
    pub(crate) fn missing_yo(&self, word: &str, lex: &crate::Lexicon) -> Option<String> {
        let strict = self.strict_yo.as_ref()?;
        if !word.contains(['е', 'Е']) || word.chars().count() > 128 || !self.accepts(word) {
            return None;
        }
        let present = |s: &str| {
            self.lang
                .encode(s)
                .is_some_and(|k| !strict.suffixes(&k, b'+').is_empty())
        };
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

    /// Optimal-string-alignment distance with adjacent transpositions.
    /// DP columns are bytes in the dictionary encoding, not document offsets.
    /// A fixed node budget bounds time on very dense prefixes.
    pub fn replacements(&self, word: &str) -> Vec<String> {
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
        let initial = (0..=key.len() as u8).collect::<Vec<_>>();
        let mut search = Search {
            speller: self,
            key: &key,
            budget: 60000,
            limit: if key.len() > 4 { 2 } else { 1 },
            path: vec![],
            found: HashMap::new(),
        };
        search.visit(dict, dict.root, &initial, &initial);
        for (from, to) in &self.pairs {
            for (start, _) in lower.match_indices(from) {
                let mut edited = lower.clone();
                edited.replace_range(start..start + from.len(), to);
                if let Some(freq) = self.frequency(&edited) {
                    search.found.insert(edited, (1, 255 - freq));
                }
            }
        }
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
                search.found.insert(format!("{a} {b}"), (cost, 0));
            }
        }
        let mut sorted: Vec<_> = search.found.into_iter().collect();
        sorted.sort_by(|(a, x), (b, y)| x.cmp(y).then(a.cmp(b)));
        sorted
            .into_iter()
            .take(20)
            .map(|(candidate, _)| {
                if word == word.to_uppercase() {
                    candidate.to_uppercase()
                } else if word.starts_with(char::is_uppercase) {
                    title(&candidate)
                } else {
                    candidate
                }
            })
            .collect()
    }
}

struct Search<'a> {
    speller: &'a Speller,
    key: &'a [u8],
    budget: usize,
    limit: u8,
    path: Vec<u8>,
    found: HashMap<String, (u8, u8)>,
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
                                self.found.insert(word, (prev[n], 255 - freq.label));
                            }
                        }
                    }
                }
                continue;
            }
            if edge.target == 0 {
                continue;
            }
            let mut row = [0u8; 49];
            row[0] = prev[0] + 1;
            let mut best = row[0];
            for j in 1..=n {
                row[j] = (prev[j] + 1)
                    .min(row[j - 1] + 1)
                    .min(prev[j - 1] + u8::from(ch != self.key[j - 1]));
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
