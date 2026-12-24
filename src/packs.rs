//! Каталоги и содержимое пакетов задаёт администратор, а не клиент HTTP.
use crate::{Checker, Language, Lexicon};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
    sync::Arc,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    locale: String,
    adapter: String,
    license: String,
}

/// Загруженные ресурсы одного языка.
pub struct Pack {
    /// Полная метка из `language.json`, например `ru-RU` или `en-US`.
    pub locale: String,
    /// Морфологический словарь, доступный в обоих режимах загрузки.
    pub lexicon: Arc<Lexicon>,
    /// Проверка текста или `None` в режиме одной морфологии.
    pub checker: Option<Checker>,
}

/// Набор установленных языков. Не подставляет другой язык при отсутствии нужного.
pub struct Packs(BTreeMap<String, Pack>);

fn valid_code(code: &str) -> bool {
    // /coverage puts language codes alongside this boolean field.
    code != "parity"
        && (2..=8).contains(&code.len())
        && code.bytes().all(|b| b.is_ascii_lowercase())
}

#[test]
fn language_codes_cannot_shadow_coverage_metadata() {
    assert!(!valid_code("parity"));
    assert!(valid_code("parityx"));
    assert!(valid_code("xx"));
}

impl Packs {
    /// Загружает по пакету из каждого выбранного подкаталога.
    ///
    /// * `resources` — корень отдельно импортированных ресурсов для адаптеров
    ///   `lt68-ru` и `lt68-en`. Адаптер `text` не читает этот каталог.
    /// * `directory` — каталог пакетов. В каждом подкаталоге, названном коротким
    ///   кодом языка, нужен `language.json`. Код `parity` зарезервирован.
    ///   Для `text` необязателен `lexicon.tsv`.
    /// * `selection` — `None` для всех языков или список кодов через запятую,
    ///   например `Some("ru,en")`. Полные метки локалей сюда не передаются.
    /// * `morphology_only` — при `true` не загружаются правила и орфография.
    ///   Иначе читаются также необязательный `disambiguation.xml` и локальные
    ///   файлы `rules/*.xml` в порядке имён.
    ///
    /// # Ошибки
    ///
    /// Пустой выбор, отсутствие запрошенного языка, неподдерживаемый адаптер,
    /// неверный манифест или ошибка чтения выбранного пакета прерывают загрузку.
    /// Для полной проверки требуется хотя бы одно активное XML-правило на язык.
    pub fn load(
        resources: &Path,
        directory: &Path,
        selection: Option<&str>,
        morphology_only: bool,
    ) -> io::Result<Self> {
        let mut selected = selection.map(|s| s.split(',').map(str::trim).collect::<BTreeSet<_>>());
        let mut entries = BTreeMap::new();
        let mut folders = Vec::new();
        for item in fs::read_dir(directory)? {
            let item = item?;
            if item.file_type()?.is_dir() {
                folders.push(item.path());
            }
        }
        folders.sort();
        for dir in folders {
            let code = dir
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| io::Error::other("invalid pack name"))?;
            if code.starts_with('.') {
                continue;
            }
            if let Some(allowed) = &mut selected {
                if !allowed.remove(code) {
                    continue;
                }
            }
            let file = dir.join("language.json");
            let manifest: Manifest = serde_json::from_slice(&fs::read(&file)?)
                .map_err(|e| io::Error::other(format!("{}: {e}", file.display())))?;
            let mut tags = manifest.locale.split('-');
            if !valid_code(code)
                || tags.next() != Some(code)
                || tags.any(|s| {
                    s.is_empty() || s.len() > 8 || !s.bytes().all(|b| b.is_ascii_alphanumeric())
                })
                || manifest.license.trim().is_empty()
            {
                return Err(io::Error::other(format!(
                    "invalid code, locale or license for {code}"
                )));
            }
            let mut lexicon = match (code, manifest.locale.as_str(), manifest.adapter.as_str()) {
                ("ru", "ru-RU", "lt68-ru") => Lexicon::load(resources, Language::Russian)?,
                ("en", "en-US", "lt68-en") => Lexicon::load(resources, Language::English)?,
                (_, _, "text") => {
                    let path = dir.join("lexicon.tsv");
                    let data = if path.try_exists()? {
                        fs::read_to_string(path)?
                    } else {
                        String::new()
                    };
                    Lexicon::from_tsv(&data)?
                }
                _ => {
                    return Err(io::Error::other(format!(
                        "unsupported adapter or locale for {code}"
                    )))
                }
            };
            let context = dir.join("disambiguation.xml");
            if !morphology_only && context.try_exists()? {
                lexicon = lexicon
                    .with_disambiguation(&fs::read_to_string(&context)?)
                    .map_err(|e| io::Error::other(format!("{}: {e}", context.display())))?;
            }
            let lexicon = Arc::new(lexicon);
            let checker = if morphology_only {
                None
            } else {
                let mut checker = Checker::from_pack(resources, &dir, lexicon.clone())?;
                let rules = dir.join("rules");
                if rules.try_exists()? {
                    let mut paths = Vec::new();
                    for entry in fs::read_dir(&rules)? {
                        let entry = entry?;
                        if entry.file_type()?.is_file()
                            && entry.path().extension().is_some_and(|e| e == "xml")
                        {
                            paths.push(entry.path());
                        }
                    }
                    paths.sort();
                    for path in paths {
                        checker
                            .grammar
                            .extend(&fs::read_to_string(&path)?)
                            .map_err(|e| io::Error::other(format!("{}: {e}", path.display())))?;
                    }
                }
                if checker.grammar.coverage.compiled == 0 {
                    return Err(io::Error::other(format!("no active rules for {code}")));
                }
                Some(checker)
            };
            entries.insert(
                code.to_owned(),
                Pack {
                    locale: manifest.locale,
                    lexicon,
                    checker,
                },
            );
        }
        if entries.is_empty() || selected.is_some_and(|s| !s.is_empty()) {
            return Err(io::Error::other(
                "no language packs or requested pack not installed",
            ));
        }
        Ok(Self(entries))
    }

    /// Пары (короткий код, пакет), отсортированные по коду.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Pack)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Поиск по точному короткому коду, например `ru`.
    pub fn by_code(&self, code: &str) -> Option<&Pack> {
        self.0.get(code)
    }
    /// Поиск по полной метке манифеста с учётом регистра, например `ru-RU`.
    pub fn by_locale(&self, locale: &str) -> Option<&Pack> {
        self.by_code(locale.split('-').next()?)
            .filter(|p| p.locale == locale)
    }
}
