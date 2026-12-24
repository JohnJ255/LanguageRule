mod derived;
mod entities;
mod geography;
mod orthography;
mod ranking;
mod resolve;

use crate::{
    morphology::title,
    tokens::{try_tokenize, Token},
    valid_word, Grammar, Language, Lexicon, Speller, WordChoice,
};
use regex::{Captures, Regex};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    ops::Range,
    path::Path,
    sync::Arc,
};

/// Группа проверок для отображения в клиенте.
#[derive(Serialize, Debug)]
pub struct Category {
    /// Код категории. Для отключения отдельного правила нужен [`Rule::id`].
    pub id: String,
    /// Название из языкового пакета.
    pub name: String,
}
/// Правило, которому соответствует замечание.
#[derive(Serialize, Debug)]
pub struct Rule {
    /// Идентификатор, принимаемый [`Checker::check`] в наборе `disabled`.
    pub id: String,
    /// Категория правила.
    pub category: Category,
}
/// Вариант исправления, а не команда автоматически изменить текст.
#[derive(Serialize, Debug)]
pub struct Replacement {
    /// Новый текст **всего** выделенного диапазона. Пустая строка означает удаление.
    pub value: String,
}
/// Замечание для исходной, ещё не исправленной строки.
///
/// Диапазон `[offset, offset + length)` задан в UTF-16, не в байтах UTF-8.
/// Не подставляйте эти числа в срез `&str`. После редактирования текста
/// пересчитайте позиции или выполните проверку заново.
#[derive(Serialize, Debug)]
pub struct Match {
    /// Начальная позиция, считая от нуля.
    pub offset: usize,
    /// Число кодовых единиц UTF-16 в выделении.
    pub length: usize,
    /// Пояснение для читателя; для программного сравнения используйте ID правила.
    pub message: String,
    /// Источник замечания.
    pub rule: Rule,
    /// Альтернативы, если правило предлагает исправление. Список может быть пуст.
    pub replacements: Vec<Replacement>,
}

/// Промежуточное совпадение движка. Публичный результат вычитки — [`Match`].
pub struct Finding {
    pub(crate) span: Range<usize>,
    pub(crate) rule: Rule,
    message: String,
    pub(crate) replacements: Vec<Replacement>,
}
impl Finding {
    pub(crate) fn new(
        span: Range<usize>,
        id: &str,
        category: &str,
        name: &str,
        msg: &str,
        suggestions: Vec<String>,
    ) -> Self {
        Self {
            span,
            rule: Rule {
                id: id.into(),
                category: Category {
                    id: category.into(),
                    name: name.into(),
                },
            },
            message: msg.into(),
            replacements: suggestions
                .into_iter()
                .map(|value| Replacement { value })
                .collect(),
        }
    }
}

/// Проверка для одного языка. Создайте один раз и повторно вызывайте [`Self::check`].
pub struct Checker {
    /// Словарь, используемый при анализе текста и подборе форм.
    pub lexicon: Arc<Lexicon>,
    /// Скомпилированные XML-правила и статистика их загрузки.
    pub grammar: Grammar,
    speller: Speller,
    name_parts: entities::NameParts,
    messages: HashMap<String, String>,
}

/// Уровень проверки для одного запроса. Не изменяет загруженный пакет.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CheckLevel {
    /// Обычная проверка HTTP: без дополнительных XML-советов `picky`.
    #[default]
    Default,
    /// Все активные правила, включая `picky`; не включает отключённые.
    Picky,
}

/// Политика восстановления «ё» для русского пакета.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum YoPolicy {
    /// Не требовать последовательной «ё». Не разрешает произвольное написание слов.
    #[default]
    Optional,
    /// Предлагать подтверждённую словарём замену «е» на «ё» через `MissingYO`.
    Consistent,
}

impl Checker {
    /// Создаёт проверку в памяти из TSV в формате [`Lexicon::from_tsv`] и
    /// XML с локальными правилами. Не подключает встроенные проверки русского
    /// и английского или общий поиск опечаток в неизвестных словах.
    ///
    /// # Ошибки
    ///
    /// Неверный TSV или XML, неподдерживаемое локальное правило или отсутствие
    /// активных правил. Проверка локальных расширений описана в [`Grammar::extend`].
    pub fn from_text(tsv: &str, xml: &str) -> io::Result<Self> {
        let mut grammar = Grammar::parse("<rules/>")?;
        grammar.extend(xml)?;
        if grammar.coverage.compiled == 0 {
            return Err(io::Error::other("no active rules"));
        }
        Ok(Self::plain(Arc::new(Lexicon::from_tsv(tsv)?), grammar))
    }

    fn plain(lexicon: Arc<Lexicon>, grammar: Grammar) -> Self {
        let speller = Speller::plain(lexicon.words().cloned().collect());
        Self {
            grammar,
            speller,
            name_parts: Default::default(),
            lexicon,
            messages: HashMap::new(),
        }
    }

    pub(crate) fn from_pack(root: &Path, dir: &Path, lexicon: Arc<Lexicon>) -> io::Result<Self> {
        let mut checker = if lexicon.lang == Language::Text {
            Self::plain(lexicon, Grammar::parse("<rules/>")?)
        } else {
            Self::load(root, lexicon)?
        };
        checker.speller.extend(dir)?;
        Ok(checker)
    }

    /// Загружает базовые правила, сообщения и орфографию из того же каталога
    /// ресурсов, что и [`Lexicon::load`]. Для локальных дополнений пакета
    /// (включая `rules/*.xml`) используйте [`crate::Packs::load`].
    ///
    /// # Ошибки
    ///
    /// Возвращает ошибку при невозможности прочитать или разобрать ресурсы.
    /// Для импортированных правил проверяйте также `grammar.coverage.exclusions`.
    pub fn load(root: &Path, lexicon: Arc<Lexicon>) -> io::Result<Self> {
        let lang = lexicon.lang;
        let dir = root.join(lang.code());
        let grammar = Grammar::imported(&fs::read_to_string(dir.join("grammar.xml"))?)?;
        let properties = fs::read_to_string(dir.join("messages.properties"))?;
        let escape = Regex::new(r"\\u([a-fA-F0-9]{4})").unwrap();
        let messages = properties
            .lines()
            .filter_map(|s| s.split_once('='))
            .map(|(key, value)| {
                let decoded = escape.replace_all(value.trim(), |c: &Captures| {
                    char::from_u32(u32::from_str_radix(&c[1], 16).unwrap())
                        .unwrap_or('�')
                        .to_string()
                });
                (key.trim().into(), decoded.into_owned())
            })
            .collect();
        Ok(Self {
            lexicon,
            grammar,
            speller: Speller::load(root, lang)?,
            name_parts: entities::NameParts::load(root, lang)?,
            messages,
        })
    }

    /// Проверяет неизменённую строку с [`YoPolicy::Optional`]. Возвращает
    /// непересекающиеся замечания по порядку их появления. Для совместимости
    /// использует [`CheckLevel::Picky`]. Для обычной проверки HTTP используйте
    /// [`Self::check_with_options`] с [`CheckLevel::Default`].
    ///
    /// * `disabled` — точные ID правил, а не названия категорий.
    /// * `personal` — допустимые написания **только для этого вызова**.
    ///   При проверке орфографии учитываются исходная форма токена и её нижний
    ///   регистр: запись `светокрыл` покрывает также `Светокрыл`, но не наоборот.
    ///   Список не добавляет словоформ и не отключает согласование или пунктуацию.
    ///
    /// Пустые наборы можно передать как `&Default::default()`.
    ///
    /// # Ошибки
    ///
    /// Более 20 000 кодовых единиц UTF-16 или превышение лимитов работы
    /// движка, числа замечаний XML или разных опечаток. Ошибка не равна
    /// пустому списку замечаний.
    pub fn check(
        &self,
        text: &str,
        disabled: &HashSet<&str>,
        personal: &HashSet<String>,
    ) -> Result<Vec<Match>, &'static str> {
        self.check_with_yo(text, disabled, personal, YoPolicy::Optional)
    }

    /// То же, что [`Self::check`], с явной политикой [`YoPolicy`].
    /// За пределами русского пакета политика не применяется.
    /// Отключение `MissingYO` и персональные написания имеют приоритет
    /// над `Consistent`. Правила об отдельных выражениях имеют собственные ID.
    ///
    /// # Ошибки
    ///
    /// Ограничения те же, что для [`Self::check`].
    pub fn check_with_yo(
        &self,
        text: &str,
        disabled: &HashSet<&str>,
        personal: &HashSet<String>,
        yo: YoPolicy,
    ) -> Result<Vec<Match>, &'static str> {
        self.check_with_options(text, disabled, personal, yo, CheckLevel::Picky)
    }

    /// Явно задаёт политику «ё» и уровень проверки. На обоих уровнях
    /// `disabled` и `personal` сохраняют действие в пределах вызова.
    ///
    /// # Ошибки
    ///
    /// Те же ограничения, что у [`Self::check`].
    pub fn check_with_options(
        &self,
        text: &str,
        disabled: &HashSet<&str>,
        personal: &HashSet<String>,
        yo: YoPolicy,
        level: CheckLevel,
    ) -> Result<Vec<Match>, &'static str> {
        self.check_with_word_choice(text, disabled, personal, yo, level, WordChoice::Off)
    }

    /// Как [`Self::check_with_options`], но позволяет отдельно включить
    /// контекстные подсказки [`WordChoice`] для русского и английского.
    /// Подсказки не вытесняют и не меняют другие замечания.
    ///
    /// # Ошибки
    ///
    /// Те же ограничения, что у [`Self::check`].
    pub fn check_with_word_choice(
        &self,
        text: &str,
        disabled: &HashSet<&str>,
        personal: &HashSet<String>,
        yo: YoPolicy,
        level: CheckLevel,
        choice: WordChoice,
    ) -> Result<Vec<Match>, &'static str> {
        if text.encode_utf16().count() > 20000 {
            return Err("text too long");
        }
        let mut tokens = crate::tokens::anchored(try_tokenize(&self.lexicon, text)?);
        let mut out = vec![];
        let ru = self.lexicon.lang == Language::Russian;
        // Ambiguous е/ё can change case or part of speech. Protect such
        // forms in XML even in optional mode; don't autocorrect homographs.
        if ru {
            let mut cache = HashMap::new();
            for t in &mut tokens {
                if t.lower.contains('е')
                    && *cache.entry(t.lower.clone()).or_insert_with(|| {
                        t.readings.iter().any(|r| r.lemma.contains('ё'))
                            || t.lower.match_indices('е').take(16).any(|(i, _)| {
                                let mut variant = t.lower.clone();
                                variant.replace_range(i..i + 2, "ё");
                                !self.lexicon.analyze(&variant).is_empty()
                            })
                    })
                {
                    t.chunks.push("MayMissingYO")
                }
            }
        }
        self.grammar.check(
            text,
            &tokens,
            &self.speller,
            &self.lexicon,
            level,
            disabled,
            personal,
            &mut out,
        )?;
        match self.lexicon.lang {
            Language::Russian => crate::agreement::russian(text, &tokens, &self.lexicon, &mut out),
            Language::English => {
                out.retain(|hit| {
                    hit.rule.id != "MISSING_HYPHEN"
                        || !derived::extreme(
                            &self.lexicon,
                            &text[hit.span.clone()],
                            &text[hit.span.end..],
                        )
                });
                crate::agreement::english(text, &tokens, &self.lexicon, &mut out);
            }
            Language::Text => {}
        }
        if self.lexicon.lang == Language::English
            && tokens
                .iter()
                .any(|t| t.lower.starts_with(['\'', '’']) || t.lower == "n't")
        {
            // Spelling checks a whole word, even when grammar needs clitics.
            tokens = crate::tokens::segments(&self.lexicon, text, false)?;
        } else {
            tokens.retain(|t| !t.raw.is_empty());
        }
        if self.lexicon.lang != Language::Text {
            self.native(text, &tokens, ru, personal, &mut out)?;
        }
        out.retain(|f| !disabled.contains(f.rule.id.as_str()));
        if ru && yo == YoPolicy::Consistent && !disabled.contains("MissingYO") {
            // A hyphen repair covers both components. Apply confirmed ё
            // to its replacement before overlap resolution drops the
            // shorter warning, so one edit is sufficient in strict mode.
            for f in out.iter_mut().filter(|f| f.rule.id == "LR_RU_JOIN_HYPHEN") {
                for replacement in &mut f.replacements {
                    if let Some(value) = crate::compounds::missing_yo(
                        &self.lexicon,
                        &self.speller,
                        &replacement.value,
                    ) {
                        replacement.value = value;
                    }
                }
            }
            let mut cache = HashMap::new();
            for token in &tokens {
                if personal.contains(token.raw) || personal.contains(&token.lower) {
                    continue;
                }
                let suggestion = cache.entry(token.raw).or_insert_with(|| {
                    self.speller
                        .missing_yo(token.raw, &self.lexicon)
                        .or_else(|| {
                            crate::compounds::missing_yo(&self.lexicon, &self.speller, token.raw)
                        })
                });
                if let Some(s) = suggestion {
                    out.push(Finding::new(
                        token.start..token.end,
                        "MissingYO",
                        "TYPOS",
                        "Проверка орфографии",
                        "При последовательном употреблении «ё» здесь нужна буква «ё».",
                        vec![s.clone()],
                    ));
                }
            }
        }
        let out = resolve::resolve(self.lexicon.lang, text, out);
        let mut utf16 = vec![0usize; text.len() + 1];
        let mut pos = 0;
        for (i, c) in text.char_indices() {
            utf16[i] = pos;
            pos += c.len_utf16();
        }
        utf16[text.len()] = pos;
        let project = |f: Finding| Match {
            offset: utf16[f.span.start],
            length: utf16[f.span.end] - utf16[f.span.start],
            message: f.message,
            rule: f.rule,
            replacements: f.replacements,
        };
        let mut matches: Vec<_> = out.map(project).collect();
        if choice == WordChoice::Strict {
            let mut hints = crate::word_choice::suggest(
                text,
                &tokens,
                self.lexicon.lang,
                &self.speller,
                disabled,
                personal,
            );
            // Compare only against resolved, non-overlapping results. Never
            // add a speculative alternative to an existing repair.
            let mut i = 0;
            hints.retain(|hint| {
                let start = utf16[hint.span.start];
                while i < matches.len() && matches[i].offset + matches[i].length <= start {
                    i += 1;
                }
                i == matches.len() || matches[i].offset >= utf16[hint.span.end]
            });
            if !hints.is_empty() {
                matches.extend(hints.into_iter().map(project));
                matches.sort_by_key(|m| m.offset);
            }
        }
        Ok(matches)
    }

    fn native(
        &self,
        text: &str,
        tokens: &[Token],
        ru: bool,
        personal: &HashSet<String>,
        out: &mut Vec<Finding>,
    ) -> Result<(), &'static str> {
        let mut cache = HashMap::new();
        let m = |key: &str| self.messages.get(key).map(String::as_str).unwrap_or("");
        let mut opening = "";
        let mut consecutive = 0usize;
        let entities = entities::Mentions::recognize(text, tokens, ru);
        let mut possessives = HashMap::new();
        let mut joined_tail = None;
        for (i, t) in tokens.iter().enumerate() {
            let prev = i.checked_sub(1).map(|j| &tokens[j]);
            let next = tokens.get(i + 1);
            let span = t.start..t.end;
            let mut emit = |span, id, cat, msg: &str, values| {
                let name = match cat {
                    "TYPOS" => "category_typo",
                    "TYPOGRAPHY" => "category_typography",
                    "MISC" => "category_misc",
                    "REPETITIONS_STYLE" => "cateogry_repetitions_style",
                    _ => "category_case",
                };
                out.push(Finding::new(span, id, cat, m(name), msg, values));
            };
            if t.has("_IS_URL") || t.has("_IS_EMAIL") {
                continue;
            }
            if !ru && t.first {
                let paragraph = prev.is_some_and(|p| text[p.end..t.start].contains("\n\n"));
                consecutive = if !paragraph && opening == t.lower {
                    consecutive + 1
                } else {
                    1
                };
                opening = &t.lower;
                if consecutive >= 3 && valid_word(opening) {
                    let message = format!(
                        "{} {}",
                        m("desc_repetition_beginning_word"),
                        m("desc_repetition_beginning_thesaurus")
                    );
                    let subject = if opening == "i" || t.readings.iter().any(|r| r.pos == "NNP") {
                        t.raw
                    } else {
                        opening
                    };
                    let alternatives = ["Furthermore, ", "Likewise, ", "Not only that, but "]
                        .iter()
                        .map(|prefix| format!("{prefix}{subject}"))
                        .collect();
                    emit(
                        span.clone(),
                        "ENGLISH_WORD_REPEAT_BEGINNING_RULE",
                        "REPETITIONS_STYLE",
                        &message,
                        alternatives,
                    );
                }
            }
            if let Some(p) = prev {
                let gap = &text[p.end..t.start];
                // Do not consume indentation, file extensions, or a spaced
                // ellipsis. Include the mark so replacing multiple spaces
                // wins over the more general one-space suggestion below.
                if matches!(t.raw, "." | "?" | "!")
                    && p.raw.ends_with(char::is_alphabetic)
                    && !gap.is_empty()
                    && gap.bytes().all(|c| c == b' ')
                    && next.is_none_or(|n| {
                        (n.space && n.raw != ".") || matches!(n.raw, "»" | "”" | ")" | "\"")
                    })
                {
                    emit(
                        p.end..t.end,
                        "LR_SPACE_BEFORE_PUNCTUATION",
                        "TYPOGRAPHY",
                        if ru {
                            "Уберите пробел перед знаком в конце предложения."
                        } else {
                            "Remove the space before the final punctuation mark."
                        },
                        vec![t.raw.to_owned()],
                    );
                }
                if gap.len() > 1 && gap.bytes().all(|c| c == b' ') {
                    emit(
                        p.end..t.start,
                        if ru {
                            "WHITESPACE_RULE"
                        } else {
                            "CONSECUTIVE_SPACES"
                        },
                        "TYPOGRAPHY",
                        m("whitespace_repetition"),
                        vec![" ".into()],
                    );
                }
                if !gap.is_empty()
                    && p.lower == t.lower
                    && valid_word(t.raw)
                    && !matches!(t.lower.as_str(), "had" | "that" | "как" | "то" | "да")
                {
                    emit(
                        p.start..t.end,
                        if ru {
                            "WORD_REPEAT_RULE"
                        } else {
                            "ENGLISH_WORD_REPEAT_RULE"
                        },
                        "MISC",
                        m("repetition"),
                        vec![p.raw.into()],
                    );
                }
                if t.raw == "," && t.space {
                    emit(
                        p.end..t.end,
                        "COMMA_PARENTHESIS_WHITESPACE",
                        "TYPOGRAPHY",
                        m("space_after_comma"),
                        vec![if next.is_some_and(|n| !n.space) {
                            ", ".into()
                        } else {
                            ",".into()
                        }],
                    );
                } else if p.raw == "," && !p.space && !t.space && valid_word(t.raw) {
                    emit(
                        p.start..t.end,
                        "COMMA_PARENTHESIS_WHITESPACE",
                        "TYPOGRAPHY",
                        m("missing_space_after_comma"),
                        vec![format!(", {}", t.raw)],
                    );
                }
                if p.last && !t.space && t.raw.starts_with(char::is_uppercase) {
                    emit(
                        span.clone(),
                        "SENTENCE_WHITESPACE",
                        "TYPOGRAPHY",
                        m("addSpaceBetweenSentences"),
                        vec![format!(" {}", t.raw)],
                    );
                }
            }
            let w = t.raw.replace(['‐', '‑'], "-").replace('’', "'");
            if !valid_word(&w) {
                continue;
            }
            if t.first && t.raw.starts_with(char::is_lowercase) {
                // A lowercased initial may itself be a common word.
                // The XML spelling filter expects either an unknown
                // word or an already capitalized proper noun; check the
                // latter reading without changing the input or offsets.
                if !ru && !t.readings.is_empty() && !personal.contains(&t.lower) {
                    if let Some(n) = next.filter(|n| {
                        !t.last
                            && n.raw.starts_with(char::is_uppercase)
                            && n.readings.is_empty()
                            && valid_word(n.raw)
                            && &text[t.end..n.start] == " "
                            && !personal.contains(n.raw)
                            && !personal.contains(&n.lower)
                            && !self.speller.accepts(n.raw)
                    }) {
                        let first = title(t.raw);
                        if self
                            .lexicon
                            .analyze(&first)
                            .iter()
                            .any(|r| r.pos.starts_with("NNP"))
                        {
                            let mut values = self
                                .speller
                                .phrases
                                .replacements(&text[t.start..n.end], &self.speller);
                            values.retain(|s| {
                                s.split_once(' ').is_some_and(|(a, b)| {
                                    a == first && b.starts_with(char::is_uppercase) && b != n.raw
                                })
                            });
                            if values.len() == 1 {
                                emit(
                                    t.start..n.end,
                                    "EN_MULTITOKEN_SPELLING_TWO",
                                    "TYPOS",
                                    m("spelling"),
                                    values,
                                );
                            }
                        }
                    }
                }
                emit(
                    span.clone(),
                    "UPPERCASE_SENTENCE_START",
                    "CASING",
                    m("incorrect_case"),
                    vec![title(t.raw)],
                );
            }
            if !ru
                && matches!(t.lower.as_str(), "a" | "an")
                && !crate::tokens::letter_label(tokens, i)
            {
                if let Some(n) = next.filter(|n| valid_word(n.raw)) {
                    let Some(sound) = crate::native::vowel_sound(n) else {
                        continue;
                    };
                    let target = if sound { "an" } else { "a" };
                    if t.lower != target {
                        let choice = if t.raw.starts_with(char::is_uppercase) {
                            title(target)
                        } else {
                            target.into()
                        };
                        emit(
                            span.clone(),
                            "EN_A_VS_AN",
                            "MISC",
                            &format!("Use “{choice}” before this sound."),
                            vec![choice],
                        );
                    }
                }
            }
            if personal.contains(&t.lower) || personal.contains(t.raw) {
                continue;
            }
            if ru && !t.last {
                if let Some(n) = next.filter(|n| {
                    &text[t.end..n.start] == " "
                        && !personal.contains(&n.lower)
                        && !personal.contains(n.raw)
                }) {
                    // A misplaced hyphen joins the indefinite particle
                    // to the next word. Require independent lexical
                    // evidence for both parts of the corrected phrase.
                    if let Some(rest) = n.raw.strip_prefix("нибудь") {
                        if let Some((_, sep)) = rest
                            .match_indices(['-', '‐', '‑'])
                            .next()
                            .filter(|(k, _)| *k == 0)
                        {
                            let tail = &rest[sep.len()..];
                            let joined = format!("{}-нибудь", t.raw);
                            if tail.chars().all(char::is_lowercase)
                                && !t.ignore_spelling
                                && !n.ignore_spelling
                                && self.speller.accepts(&joined)
                                && self.speller.accepts(tail)
                                && !self.speller.forbidden(&joined)
                                && !self.speller.forbidden(tail)
                                && !self.lexicon.analyze(&joined).is_empty()
                            {
                                emit(t.start..n.end,"LR_RU_PARTICLE_BOUNDARY","TYPOS",
                                    "Частица «нибудь» присоединяется к предыдущему слову через дефис.",
                                    vec![format!("{}{sep}нибудь {tail}",t.raw)]);
                            }
                        }
                    }
                    // Missing separator in an inflected geographical
                    // name. Require the dictionary spelling of the
                    // complete compound, not just two capital letters.
                    if t.raw.starts_with(char::is_uppercase)
                        && n.raw.starts_with(char::is_uppercase)
                        && t.readings.iter().any(|r| r.pos == "ADJ:Posit")
                        && !t.ignore_spelling
                        && !n.ignore_spelling
                    {
                        let joined = format!("{}-{}", t.raw, n.raw);
                        if let Some(value) =
                            crate::compounds::proper_compound(&self.lexicon, &self.speller, &joined)
                        {
                            if value == joined && !self.speller.forbidden(&joined) {
                                emit(
                                    t.start..n.end,
                                    "RU_COMPOUNDS",
                                    "MISC",
                                    "Эти слова должны быть написаны через дефис.",
                                    vec![value],
                                );
                            }
                        }
                    }
                    let half = t.lower == "пол"
                        && crate::compounds::half(&self.lexicon, &n.lower)
                        && n.readings.iter().any(|r| {
                            matches!(
                                r.lemma.as_str(),
                                "яблоко"
                                    | "лимон"
                                    | "апельсин"
                                    | "огурец"
                                    | "луковица"
                                    | "ананас"
                                    | "арбуз"
                                    | "абрикос"
                                    | "литр"
                                    | "лист"
                                    | "ложка"
                            )
                        });
                    if matches!(t.raw, "пол" | "Пол")
                        && n.raw == n.lower
                        // "На пол упали книги" also permits "на пол книги упали".
                        && !(prev.is_some_and(|p| matches!(p.lower.as_str(), "на" | "под" | "об"))
                            && n.original_readings().iter().any(|r| {
                                r.pos.starts_with("NN:") && r.pos.ends_with(":PL:Nom")
                            }))
                        && crate::compounds::half_measure(&self.lexicon, &n.lower)
                    {
                        emit(
                            t.start..n.end,
                            "LR_RU_HALF_MEASURE",
                            "TYPOS",
                            "Если имеется в виду половина, здесь «пол» пишется слитно.",
                            vec![format!("{}{}", t.raw, n.raw)],
                        );
                    } else if half
                        || crate::compounds::shade_pair(
                            &self.lexicon,
                            &t.lower,
                            n,
                            tokens.get(i + 2),
                        )
                    {
                        emit(
                            t.start..n.end,
                            "LR_RU_JOIN_HYPHEN",
                            "TYPOS",
                            "Проверьте написание через дефис.",
                            vec![format!("{}-{}", t.raw, n.raw)],
                        );
                    }
                }
            }
            if ru && !t.ignore_spelling && w.contains('-') {
                if let Some(name) =
                    crate::compounds::proper_compound(&self.lexicon, &self.speller, t.raw)
                {
                    if name != t.raw {
                        emit(
                            span,
                            "MORFOLOGIK_RULE_RU_RU",
                            "TYPOS",
                            m("spelling"),
                            vec![name],
                        );
                    }
                    continue;
                }
            }
            // A spelling attested only as an adjective is not an
            // unconditional exception when the noun phrase ends here.
            if !ru
                && !t.ignore_spelling
                && w.contains('-')
                && !personal.contains(&w)
                && !t.first
                && prev.is_some_and(|p| &text[p.end..t.start] == " ")
                && next.is_some_and(|n| n.start == t.end && matches!(n.raw, "." | "!" | "?"))
            {
                if let Some(value) = derived::terminal_noun(&self.lexicon, &self.speller, &w, prev)
                {
                    emit(
                        span,
                        "MORFOLOGIK_RULE_EN_US",
                        "TYPOS",
                        m("spelling"),
                        vec![value],
                    );
                    continue;
                }
            }
            if t.ignore_spelling
                || self.speller.accepts(&w)
                || (ru && self.speller.attested_yo(&w, &self.lexicon))
                || (!ru && self.speller.closed_noun(t))
                || (ru
                    && t.lower
                        .strip_prefix("пол")
                        .is_some_and(|s| crate::compounds::half_measure(&self.lexicon, s)))
                || (!ru && w.ends_with("'d") && t.has("VBN"))
                || (!ru
                    && w.strip_suffix("'s")
                        .is_some_and(|base| self.speller.accepts(base)))
                || (ru && w.contains('-') && !self.speller.forbidden(&w) && {
                    let lower = w.to_lowercase();
                    crate::compounds::accepts(&self.lexicon, &lower)
                        || crate::compounds::listed_inflection(&self.lexicon, &self.speller, &lower)
                })
            {
                continue;
            }
            if !ru && w.contains('-') {
                if joined_tail == Some(i) {
                    continue;
                }
                let before = prev.filter(|p| !t.first && &text[p.end..t.start] == " ");
                let after = next.filter(|n| !t.last && &text[t.end..n.start] == " ");
                if let (Some(n), Some(head)) = (after, tokens.get(i + 2)) {
                    if !n.last
                        && !n.ignore_spelling
                        && !personal.contains(n.raw)
                        && !personal.contains(&n.lower)
                        && &text[n.end..head.start] == " "
                    {
                        if let Some(value) = derived::separated(t.raw, n.raw, head) {
                            emit(
                                t.start..n.end,
                                "MORFOLOGIK_RULE_EN_US",
                                "TYPOS",
                                m("spelling"),
                                vec![value],
                            );
                            joined_tail = Some(i + 1);
                            continue;
                        }
                    }
                }
                let complement = derived::following(text, t, &tokens[i + 1..], after);
                match derived::classify(&self.lexicon, &self.speller, &w, before, complement) {
                    derived::Decision::Accept => continue,
                    derived::Decision::Correct(mut value) => {
                        if let Some((_, sep)) = t.raw.match_indices(['‐', '‑']).next() {
                            value = value.replacen('-', sep, 1);
                        }
                        emit(
                            span,
                            "MORFOLOGIK_RULE_EN_US",
                            "TYPOS",
                            m("spelling"),
                            vec![value],
                        );
                        continue;
                    }
                    derived::Decision::Unknown => {}
                }
            }
            if cache.len() >= 256 && !cache.contains_key(t.raw) {
                return Err("distinct misspelling limit");
            }
            let (mut replacements, needs_head) = cache
                .entry(t.raw)
                .or_insert_with(|| {
                    if w.contains('-') {
                        return self.speller.compound_choices(&self.lexicon, &w);
                    }
                    if ru {
                        if t.lower
                            .strip_prefix("пол")
                            .is_some_and(|s| crate::compounds::half(&self.lexicon, s))
                        {
                            if let Some((offset, _)) = w.char_indices().nth(3) {
                                return (vec![format!("{}-{}", &w[..offset], &w[offset..])], false);
                            }
                        }
                    }
                    let mut words = self.speller.replacements(&w);
                    if ru && t.readings.is_empty() {
                        if let Some(form) =
                            crate::agreement::verb_spelling(&t.lower, &self.lexicon, &self.speller)
                        {
                            let form = if w == w.to_uppercase() {
                                form.to_uppercase()
                            } else if w.starts_with(char::is_uppercase) {
                                title(&form)
                            } else {
                                form
                            };
                            words.retain(|v| *v != form);
                            words.insert(0, form);
                            words.truncate(20);
                        }
                    }
                    (words, false)
                })
                .clone();
            if ru && w.contains('-') && !t.last {
                if let Some(head) = next.filter(|n| &text[t.end..n.start] == " ") {
                    crate::compounds::rank_particle(&self.lexicon, &w, head, &mut replacements);
                }
            }
            if needs_head {
                replacements.retain(|word| {
                    !t.last
                        && next.is_some_and(|head| {
                            &text[t.end..head.start] == " "
                                && orthography::modifier(&self.lexicon, &self.speller, word, head)
                        })
                });
            }
            if let Some((_, sep)) = t.raw.match_indices(['‐', '‑']).next() {
                if w.matches('-').count() == 1 {
                    for word in &mut replacements {
                        *word = word.replacen('-', sep, 1);
                    }
                }
            }
            // Only alternatives are cached; the same token may be a name
            // here but a misspelling outside this particular group.
            if (entities.protects(i, t, &self.lexicon, &replacements)
                || (self.name_parts.protects(
                    text,
                    tokens,
                    i,
                    &self.lexicon,
                    &self.speller,
                    &replacements,
                ) && !self.speller.forbidden(&w))
                || orthography::name(text, tokens, i, &self.lexicon, &replacements))
                && !(ru && self.name_parts.likely_typo(t.raw))
                || (geography::local_place(text, tokens, i, &self.lexicon, &replacements)
                    && !self.speller.forbidden(&w))
                || (!ru
                    && replacements.is_empty()
                    && w.contains('-')
                    && orthography::named_compound(&self.lexicon, &self.speller, &w))
                || (!ru
                    && !t.last
                    && w.contains('-')
                    && replacements.iter().all(|s| {
                        s.contains(['-', '‐', '‑'])
                            || w.strip_suffix("-wide")
                                .is_some_and(|base| s.strip_suffix("wide") == Some(base))
                            || w.strip_suffix("-lined")
                                .is_some_and(|base| s.strip_suffix("lined") == Some(base))
                    })
                    && next.is_some_and(|n| {
                        &text[t.end..n.start] == " "
                            && orthography::modifier(&self.lexicon, &self.speller, &w, n)
                    }))
            {
                continue;
            }
            // Context belongs to an occurrence, never to the spelling cache.
            if !ru {
                ranking::prefer_interior(
                    &self.lexicon,
                    &self.speller,
                    prev,
                    t,
                    next,
                    &mut replacements,
                );
            }
            ranking::order(&self.lexicon, ru, prev, t, next, &mut replacements);
            if !ru {
                if replacements.is_empty() {
                    if let Some(name) =
                        entities::english::surname(text, tokens, i, &self.lexicon, &self.speller)
                    {
                        // As for possessives, cache only suggestions and only
                        // for one stem per bounded misspelling-cache entry.
                        let choices = possessives
                            .entry(name.stem)
                            .or_insert_with(|| self.speller.replacements(name.stem));
                        if name.permits(&self.lexicon, choices) {
                            continue;
                        }
                    }
                    if let Some(stem) = entities::proprietor(text, tokens, i) {
                        // A misspelled name can have no close alternatives
                        // with the possessive suffix attached. Check both.
                        let choices = possessives
                            .entry(stem)
                            .or_insert_with(|| self.speller.replacements(stem));
                        if entities::distant(stem, choices) && self.lexicon.analyze(stem).is_empty()
                        {
                            continue;
                        }
                    }
                }
                if let Some(stem) = orthography::possessive_stem(text, tokens, i) {
                    let choices = possessives
                        .entry(stem)
                        .or_insert_with(|| self.speller.replacements(stem));
                    if choices.is_empty() && replacements.is_empty() {
                        continue;
                    }
                    let lower: Vec<_> = stem.chars().flat_map(char::to_lowercase).collect();
                    if let Some(name) = choices.iter().find(|s| {
                        s.as_str() != stem
                            && s.starts_with(char::is_uppercase)
                            && !s.contains(' ')
                            && entities::near(&lower, s)
                            && self.lexicon.analyze(s).iter().any(|r| r.pos == "NNP")
                    }) {
                        let fixed = format!("{}{}", name, &t.raw[stem.len()..]);
                        replacements.retain(|s| *s != fixed);
                        replacements.insert(0, fixed);
                        replacements.truncate(20);
                    }
                }
            }
            if let Some(split) = self.speller.article_split(t, prev, next) {
                replacements.retain(|s| s != &split);
                replacements.insert(0, split);
                replacements.truncate(20);
            }
            emit(
                span,
                if ru {
                    "MORFOLOGIK_RULE_RU_RU"
                } else {
                    "MORFOLOGIK_RULE_EN_US"
                },
                "TYPOS",
                m("spelling"),
                replacements,
            );
        }
        crate::native::pairs(tokens, ru, out);
        crate::native::repeated::check(text, tokens, ru, out);
        Ok(())
    }
}
