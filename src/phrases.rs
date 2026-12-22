//! Dictionary-based matching for multi-word names. Canonical display forms
//! are stored separately from the comparison keys; no XML examples are read.
use crate::{valid_word, Speller};
use std::{
    collections::{BTreeSet, HashMap},
    fs, io,
    path::Path,
};

#[derive(Default)]
pub(crate) struct Phrases {
    buckets: HashMap<(usize, char), Vec<Entry>>,
}
struct Entry {
    value: String,
    keys: Vec<Vec<char>>,
}

fn key(word: &str) -> Vec<char> {
    word.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'è' | 'é' | 'ë' | 'ê' => 'e',
            'í' | 'ï' | 'ì' | 'î' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            'š' => 's',
            'ž' => 'z',
            'ý' | 'ÿ' => 'y',
            '’' => '\'',
            c => c,
        })
        .collect()
}

// Optimal string alignment with a cutoff; the caller bounds both words.
fn distance(a: &[char], b: &[char], max: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > max {
        return None;
    }
    if a == b {
        return Some(0);
    }
    if max == 0 {
        return None;
    }
    let mut prev: [usize; 33] = std::array::from_fn(|i| i);
    let mut older = prev;
    for (i, x) in a.iter().enumerate() {
        let mut row = [0; 33];
        row[0] = i + 1;
        let mut best = i + 1;
        for (j, y) in b.iter().enumerate() {
            let mut cost = (prev[j + 1] + 1)
                .min(row[j] + 1)
                .min(prev[j] + usize::from(x != y));
            if i != 0 && j != 0 && a[i - 1] == *y && b[j - 1] == *x {
                cost = cost.min(older[j - 1] + 1)
            }
            row[j + 1] = cost;
            best = best.min(cost);
        }
        if best > max {
            return None;
        }
        older = prev;
        prev = row;
    }
    (prev[b.len()] <= max).then_some(prev[b.len()])
}

impl Phrases {
    pub(crate) fn load(dir: &Path) -> io::Result<Self> {
        let mut index = Self::default();
        for file in ["multiwords.txt", "specific_case.txt", "spelling_global.txt"] {
            for row in fs::read_to_string(dir.join(file))?.lines() {
                let phrase = row
                    .trim_start_matches('\u{feff}')
                    .split(['#', '\t'])
                    .next()
                    .unwrap()
                    .trim();
                if !phrase.contains(' ') || !phrase.contains(char::is_uppercase) {
                    continue;
                }
                index.insert(phrase)
            }
        }
        Ok(index)
    }

    fn insert(&mut self, phrase: &str) {
        let words: Vec<_> = phrase.split_whitespace().collect();
        if !(2..=4).contains(&words.len()) || words.iter().any(|w| !valid_word(w)) {
            return;
        }
        let keys: Vec<_> = words.iter().map(|w| key(w)).collect();
        if keys.iter().any(|k| k.is_empty() || k.len() > 32) {
            return;
        }
        self.buckets
            .entry((keys.len(), keys[0][0]))
            .or_default()
            .push(Entry {
                keys,
                value: words.join(" "),
            });
    }

    pub(crate) fn replacements(&self, text: &str, speller: &Speller) -> Vec<String> {
        let words: Vec<_> = text.split_whitespace().collect();
        let keys: Vec<_> = words.iter().map(|w| key(w)).collect();
        if !(2..=4).contains(&keys.len()) || keys.iter().any(|k| k.is_empty() || k.len() > 32) {
            return vec![];
        }
        let Some(bucket) = self.buckets.get(&(keys.len(), keys[0][0])) else {
            return vec![];
        };
        let size = keys.iter().map(Vec::len).sum::<usize>();
        if size < 7 || words.iter().all(|w| speller.accepts(w)) {
            return vec![];
        }
        let limit = if words.len() >= 3 && size >= 13 {
            3
        } else if size <= 9 {
            1
        } else if size <= 14 {
            2
        } else {
            3
        };
        let mut best = limit + 1;
        let mut values = BTreeSet::new();
        'candidate: for entry in bucket {
            let mut score = 0;
            for (i, (a, b)) in keys.iter().zip(&entry.keys).enumerate() {
                if a == b {
                    continue;
                }
                if a.len().min(b.len()) <= 2 || a[0] != b[0] && a.len().min(b.len()) < 5 {
                    continue 'candidate;
                }
                let max = if b.len() >= 6 { 2 } else { 1 };
                let Some(d) = distance(a, b, max.min(limit - score)) else {
                    continue 'candidate;
                };
                // A different, valid lowercase word is weak evidence for a name.
                if words[i].starts_with(char::is_lowercase) && speller.accepts(words[i]) {
                    continue 'candidate;
                }
                score += d;
                if score > best {
                    continue 'candidate;
                }
            }
            if score == 0
                && (entry.value.split_whitespace().eq(words.iter().copied())
                    || text == text.to_uppercase())
            {
                return vec![];
            }
            if score < best {
                values.clear();
                best = score
            }
            values.insert(entry.value.clone());
            if values.len() > 6 {
                values.pop_last();
            }
        }
        if values.len() > 5 {
            return vec![];
        }
        values.into_iter().collect()
    }
}

#[test]
fn phrases_rank_unicode_edits_and_ignore_exact_or_ordinary_words() {
    let mut names = Phrases::default();
    names.insert("Élina Narvel");
    names.insert("Élina Navrelle");
    let spelling = Speller::plain(["small".into(), "table".into()].into_iter().collect());
    assert_eq!(
        names.replacements("Elina Navrel", &spelling),
        ["Élina Narvel"]
    );
    assert!(names.replacements("Élina Narvel", &spelling).is_empty());
    names.insert("Small Tables");
    assert!(names.replacements("small table", &spelling).is_empty());
    assert!(names.replacements("Elina Verylong", &spelling).is_empty());
}
