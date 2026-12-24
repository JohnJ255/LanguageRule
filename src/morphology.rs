use crate::fsa::{expand, Fsa};
use encoding_rs::{Encoding, KOI8_R, UTF_8};
use regex::Regex;
use serde::Serialize;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs, io,
    path::Path,
    sync::LazyLock,
};

/// Вариант морфологического адаптера. Не заменяет полную локаль пакета.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    /// Русский словарь из отдельно импортированных данных.
    Russian,
    /// Английский словарь из отдельно импортированных данных.
    English,
    /// Собственный TSV-словарь. Действительная локаль хранится в [`crate::Pack`].
    Text,
}

impl Language {
    /// `ru`, `en` или `und` для произвольного TSV-словаря.
    pub fn code(self) -> &'static str {
        match self {
            Self::Russian => "ru",
            Self::English => "en",
            Self::Text => "und",
        }
    }
    fn encoding(self) -> &'static Encoding {
        match self {
            Self::Russian => KOI8_R,
            Self::English | Self::Text => UTF_8,
        }
    }
    pub(crate) fn encode(self, word: &str) -> Option<Vec<u8>> {
        let (bytes, _, errors) = self.encoding().encode(word);
        (!errors).then(|| bytes.into_owned())
    }
    pub(crate) fn decode(self, bytes: &[u8]) -> Option<String> {
        self.encoding()
            .decode_without_bom_handling_and_without_replacement(bytes)
            .map(|s| s.into_owned())
    }
}

/// Один словарный разбор. У слова может быть несколько лемм и наборов признаков.
#[derive(Clone, Debug, Serialize, PartialEq, Eq, Hash)]
pub struct Reading {
    /// Начальная форма слова.
    pub lemma: String,
    /// Тег части речи с признаками в формате конкретного словаря.
    pub pos: String,
}

fn family(pos: &str, lang: Language) -> &str {
    match lang {
        Language::Text => pos.split(':').next().unwrap(),
        Language::English => {
            if pos
                .strip_prefix("NN")
                .is_some_and(|tail| tail.chars().all(|c| matches!(c, 'P' | 'S')))
            {
                "NN"
            } else if pos.starts_with("VB") {
                "VB"
            } else if pos.starts_with("JJ") {
                "JJ"
            } else {
                pos
            }
        }
        Language::Russian => {
            for name in ["NN:Name", "NN:Patr", "NN:Fam"] {
                if pos == name || pos.strip_prefix(name).is_some_and(|s| s.starts_with(':')) {
                    return name;
                }
            }
            pos.split(':').next().unwrap()
        }
    }
}

/// Результат [`Lexicon::forms`]. Ориентируйтесь на статус, а не на размер набора.
#[derive(Debug, Serialize)]
pub struct Forms {
    /// `confirmed` — одна лемма и группа тегов; `ambiguous` — неоднозначность
    /// или превышение лимита; `unknown` — разборов нет.
    pub status: &'static str,
    /// Заполнено только при `confirmed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lemma: Option<String>,
    /// Другие подтверждённые формы без повторов. Нижний регистр предпочтителен,
    /// но только если он сохраняет однозначность разбора.
    pub forms: BTreeSet<String>,
}

/// Проверяет только формат, не наличие в словаре: до 128 символов Unicode,
/// группы букв с необязательными разделителями `-`, `'` или `’` между ними.
pub fn valid_word(word: &str) -> bool {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{L}+([-’']\p{L}+)*$").unwrap());
    word.chars().count() <= 128 && WORD.is_match(word)
}

type Changes = HashMap<String, Vec<Reading>>;

fn changes(root: &Path, name: &str) -> io::Result<Changes> {
    let mut entries = Changes::new();
    for suffix in ["", "_custom"] {
        let path = root.join(format!("{name}{suffix}.txt"));
        if !path.exists() && !suffix.is_empty() {
            continue;
        }
        for line in fs::read_to_string(path)?.lines() {
            let line = line.trim_start_matches('\u{feff}').trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let fields: Vec<_> = line.split('\t').collect();
            if fields.len() < 3 {
                return Err(io::Error::other("invalid supplemental reading"));
            }
            entries.entry(fields[0].into()).or_default().push(Reading {
                lemma: fields[1].into(),
                pos: fields[2].into(),
            });
        }
    }
    Ok(entries)
}

/// Словарь анализа и образования форм для одного адаптера.
pub struct Lexicon {
    /// Адаптер, выбранный при загрузке.
    pub lang: Language,
    pub(crate) context: crate::grammar::disambiguation::Rules,
    analysis: Option<Fsa>,
    synthesis: Option<Fsa>,
    reverse: HashMap<String, Vec<(String, String)>>,
    tags: HashSet<String>,
    added: Changes,
    removed: Changes,
}

pub(crate) fn title(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

impl Lexicon {
    /// Строит словарь в памяти. Строка TSV содержит ровно три поля:
    /// словоформа, лемма и тег вида `часть_речи:признаки`. Признаки необязательны.
    /// Пустые строки и строки с `#` в начале пропускаются. Для омонимов
    /// добавляйте отдельную строку на каждый разбор.
    ///
    /// ```
    /// use languagerule::Lexicon;
    ///
    /// let lex = Lexicon::from_tsv(
    ///     "nira\tnira\tN:SG\nniri\tnira\tN:PL\nmelo\tmelo\tN\nmelo\tmel\tV\n"
    /// )?;
    /// assert_eq!(lex.analyze("melo").len(), 2);
    /// assert_eq!(lex.forms("melo").status, "ambiguous");
    /// assert!(lex.forms("nira").forms.contains("niri"));
    /// assert_eq!(lex.forms("zani").status, "unknown");
    /// # Ok::<(), std::io::Error>(())
    /// ```
    ///
    /// # Ошибки
    ///
    /// Число полей отличается от трёх, слово или лемма не проходят [`valid_word`],
    /// тег пуст, начинается с двоеточия или длиннее 256 байт.
    pub fn from_tsv(data: &str) -> io::Result<Self> {
        let mut added = Changes::new();
        let mut reverse = HashMap::<String, Vec<(String, String)>>::new();
        for (i, line) in data.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let row: Vec<_> = line.split('\t').collect();
            if row.len() != 3
                || !valid_word(row[0])
                || !valid_word(row[1])
                || row[2].is_empty()
                || row[2].starts_with(':')
                || row[2].len() > 256
            {
                return Err(io::Error::other(format!("invalid lexicon row {}", i + 1)));
            }
            let reading = Reading {
                lemma: row[1].into(),
                pos: row[2].into(),
            };
            let list = added.entry(row[0].to_string()).or_default();
            if !list.contains(&reading) {
                reverse
                    .entry(reading.lemma.clone())
                    .or_default()
                    .push((row[0].into(), reading.pos.clone()));
                list.push(reading);
            }
        }
        Ok(Self {
            lang: Language::Text,
            context: Default::default(),
            added,
            reverse,
            analysis: None,
            synthesis: None,
            removed: Changes::new(),
            tags: HashSet::new(),
        })
    }

    pub(crate) fn words(&self) -> impl Iterator<Item = &String> {
        self.added.keys()
    }

    /// Заменяет контекстные правила для [`crate::tokenize`]. Словарные
    /// ответы [`Self::analyze`] и [`Self::forms`] не меняются.
    ///
    /// # Ошибки
    ///
    /// Неверный документ, неподдерживаемая конструкция или повторный ID.
    pub fn with_disambiguation(mut self, xml: &str) -> io::Result<Self> {
        self.context = crate::grammar::disambiguation::Rules::parse(xml)?;
        Ok(self)
    }

    /// Active context pass, separate from user-visible grammar rules.
    pub fn context_rules(&self) -> &crate::ContextRules {
        &self.context
    }

    /// Загружает морфологию из подкаталога `ru` или `en` доверенного
    /// каталога ресурсов 6.8. Не загружает грамматику и орфографию.
    ///
    /// # Ошибки
    ///
    /// Не удалось прочитать ресурсы или запрошен [`Language::Text`].
    /// Для текстового словаря используйте [`Self::from_tsv`].
    pub fn load(root: &Path, lang: Language) -> io::Result<Self> {
        let dir = root.join(lang.code());
        let (name, tags) = match lang {
            Language::Russian => ("russian", "tags_russian.txt"),
            Language::English => ("english", "english_tags.txt"),
            Language::Text => return Err(io::Error::other("use from_tsv for a text lexicon")),
        };
        Ok(Self {
            lang,
            context: Default::default(),
            analysis: Some(Fsa::open(&dir.join(format!("{name}.dict")))?),
            synthesis: Some(Fsa::open(&dir.join(format!("{name}_synth.dict")))?),
            reverse: HashMap::new(),
            tags: fs::read_to_string(dir.join(tags))?
                .lines()
                .map(|l| l.trim().into())
                .collect(),
            added: changes(&dir, "added")?,
            removed: changes(&dir, "removed")?,
        })
    }

    pub(crate) fn lookup(&self, word: &str, out: &mut Vec<Reading>) {
        let Some(key) = self.lang.encode(word) else {
            return;
        };
        let removed = self.removed.get(word);
        for bytes in self.analysis.iter().flat_map(|d| d.suffixes(&key, b'+')) {
            let Some(i) = bytes.iter().position(|b| *b == b'+') else {
                continue;
            };
            let Some(lemma) = expand(&key, &bytes[..i]).and_then(|v| self.lang.decode(&v)) else {
                continue;
            };
            let Some(pos) = self.lang.decode(&bytes[i + 1..]) else {
                continue;
            };
            let reading = Reading { lemma, pos };
            if !removed.is_some_and(|list| list.contains(&reading)) {
                out.push(reading);
            }
        }
        if let Some(list) = self.added.get(word) {
            out.extend_from_slice(list);
        }
    }

    /// Возвращает словарные разборы без учёта соседних слов, в том числе
    /// для продуктивных сочетаний с подтверждённой главной частью. Для неизвестной
    /// или недопустимой формы список пуст. Для разбора в контексте см.
    /// [`crate::tokenize`] и [`crate::Token::original_readings`].
    pub fn analyze(&self, word: &str) -> Vec<Reading> {
        if !valid_word(word) {
            return vec![];
        }
        let word = match self.lang {
            Language::English => word.replace('’', "'"),
            Language::Russian => word.replace('ʼ', "ъ").replace('ѝ', "и"),
            Language::Text => word.to_owned(),
        };
        let lower = word.to_lowercase();
        let upper = word.to_uppercase() == word;
        let mut result = vec![];
        self.lookup(&word, &mut result);
        if lower != word && (upper || word == title(&lower)) {
            self.lookup(&lower, &mut result);
        }
        if result.is_empty()
            && match self.lang {
                Language::Russian => lower == word,
                Language::English => upper,
                Language::Text => false,
            }
        {
            self.lookup(&title(&lower), &mut result);
        }
        if result.is_empty()
            && crate::compounds::productive::parts(self.lang, &lower).is_some()
            && (word == lower || upper || word == title(&lower))
            && !self.removed.contains_key(&word)
            && !self.removed.contains_key(&lower)
        {
            return crate::compounds::productive::readings(self, &lower);
        }
        result
    }

    /// Возвращает только формы, для которых повторный анализ подтверждает
    /// ту же лемму и группу тегов. Если написание в нижнем регистре не проходит
    /// проверку, сохраняется словарный регистр. Исходное слово исключается без
    /// учёта регистра. При превышении 256 подтверждённых альтернатив результат
    /// `ambiguous`, а не усечённый список.
    /// Для [`Language::Text`] ключ леммы чувствителен к регистру, а группу
    /// определяет часть тега до первого `:`.
    pub fn forms(&self, word: &str) -> Forms {
        let empty = |status| Forms {
            status,
            lemma: None,
            forms: BTreeSet::new(),
        };
        let readings = self.analyze(word);
        let Some(selected) = readings.last() else {
            return empty("unknown");
        };
        let lemma = selected.lemma.to_lowercase();
        let group = family(&selected.pos, self.lang);
        let belongs = |r: &Reading| {
            let same = match self.lang {
                Language::Text => r.lemma == selected.lemma,
                _ => r.lemma.to_lowercase() == lemma,
            };
            same && family(&r.pos, self.lang) == group
        };
        if !readings.iter().all(belongs) {
            return empty("ambiguous");
        }
        // Confirm the full set of readings, never merely the generated tag.
        let confirmed = |surface: &str| {
            let readings = self.analyze(surface);
            !readings.is_empty() && readings.iter().all(belongs)
        };
        let input = word.to_lowercase();
        let mut forms = BTreeSet::new();
        for form in self.generate(&selected.lemma, |pos| family(pos, self.lang) == group) {
            let lower = form.to_lowercase();
            if lower == input || !confirmed(&form) {
                continue;
            }
            // Lowercasing a name can produce an unknown or unrelated word.
            // Ordinary lowercase candidates need no second lookup.
            forms.insert(if lower == form || confirmed(&lower) {
                lower
            } else {
                form
            });
            if forms.len() > 256 {
                return empty("ambiguous");
            }
        }
        Forms {
            status: "confirmed",
            lemma: Some(selected.lemma.clone()),
            forms,
        }
    }

    // XML transformations request inflections, not a confirmed dictionary
    // family. The latter requires a separate ambiguity check in forms().
    pub(crate) fn generate(&self, lemma: &str, accept: impl Fn(&str) -> bool) -> BTreeSet<String> {
        use crate::compounds::productive;
        let forms = self.dictionary_forms(lemma, &accept);
        if !forms.is_empty() {
            return forms;
        }
        let Some((prefix, head)) = productive::parts(self.lang, lemma) else {
            return forms;
        };
        // An existing dictionary entry takes precedence even if the
        // requested tag is absent. Never recurse into compound generation.
        let mut direct = Vec::new();
        self.lookup(lemma, &mut direct);
        if !direct.is_empty()
            || self.removed.contains_key(lemma)
            || !productive::readings(self, lemma)
                .iter()
                .any(|r| r.lemma == lemma)
        {
            return forms;
        }
        if self.lang == Language::English {
            // Only two potential surfaces in these regular countable
            // noun classes. Validate both, including the singular: the
            // synthesis dictionary does not always include bare nouns.
            return [lemma.to_owned(), format!("{lemma}s")]
                .into_iter()
                .filter(|word| {
                    productive::readings(self, word)
                        .iter()
                        .any(|r| r.lemma == lemma && accept(&r.pos))
                })
                .collect();
        }
        self.dictionary_forms(head, |tag| {
            productive::head_tag(self.lang, tag) && accept(tag)
        })
        .into_iter()
        .map(|word| format!("{prefix}{word}"))
        .collect()
    }

    fn dictionary_forms(&self, lemma: &str, accept: impl Fn(&str) -> bool) -> BTreeSet<String> {
        let mut forms = BTreeSet::new();
        // A synthesis key is lemma|POS. Removal counts include the POS bytes.
        if let Some(rows) = self.reverse.get(lemma) {
            forms.extend(
                rows.iter()
                    .filter(|(_, pos)| accept(pos))
                    .map(|(word, _)| word.clone()),
            );
        }
        if let (Some(key), Some(dict)) = (self.lang.encode(lemma), &self.synthesis) {
            for suffix in dict.suffixes(&key, b'|') {
                let Some(i) = suffix.iter().position(|b| *b == b'+') else {
                    continue;
                };
                let Some(pos) = self.lang.decode(&suffix[..i]) else {
                    continue;
                };
                if !self.tags.contains(&pos) || !accept(&pos) {
                    continue;
                }
                let mut tagged = key.clone();
                tagged.push(b'|');
                tagged.extend_from_slice(&suffix[..i]);
                let Some(form) =
                    expand(&tagged, &suffix[i + 1..]).and_then(|v| self.lang.decode(&v))
                else {
                    continue;
                };
                forms.insert(form);
            }
        }
        forms
    }
}
