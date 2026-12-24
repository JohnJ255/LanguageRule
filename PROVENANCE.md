# Происхождение материалов и границы выпуска

**Выпуск исходников.** Собственные код, правила, документация, синтетические
тесты и учебный пакет LanguageRule — [LGPL-2.1-or-later](LICENSE), без гарантии.
Текст лицензии FSF воспроизведён без изменений из Ubuntu common-licenses.
Начальная часть `.gitignore` из исходного репозитория — [шаблон Rust](https://github.com/github/gitignore/blob/main/Rust.gitignore)
под [CC0-1.0](https://github.com/github/gitignore/blob/main/LICENSE).
Это независимая реализация, не поставка или официальный порт LanguageTool.
См. [процедуру проверки](docs/release.md).

**Отдельно от исходников.** В Git нет импортированных языковых данных,
зависимостей Cargo в исходном виде, собранных исполняемых файлов или образов.
Профиль `independent` не загружает дистрибутив 6.8. Обычная сборка импортирует
данные на машине сборщика; получившийся образ **уже содержит** их. Этот проект
не публикует такие образы, выгрузки или кэши. Условия ниже — технический
реестр, а не юридическая гарантия или дополнительное ограничение прав по LGPL.

## Аудит внешних данных 6.8

Проверено 65 импортируемых файлов до добавления локальных пакетов.
[Перечень](tools/check_resources.py) группирует точные имена и фиксирует
контрольные суммы каждой группы, не включая содержимое файлов. Docker
останавливает сборку при несовпадении, лишних файлах или утрате уведомлений.
Вне Docker вызовите `python3 -B tools/check_resources.py "$PROOF_DATA"` сразу
после импорта. На группу считается SHA-256 последовательности строк UTF-8
`путь пробел sha256_файла LF` в порядке сортировки путей.

| Группа | Файлов | Результат и граница проверки |
|---|---:|---|
| `distribution` | 13 | [COPYING](https://raw.githubusercontent.com/languagetool-org/languagetool/v6.8/languagetool-standalone/COPYING.txt), [README поставки](https://raw.githubusercontent.com/languagetool-org/languagetool/v6.8/languagetool-standalone/README.md) и [уведомления](https://raw.githubusercontent.com/languagetool-org/languagetool/v6.8/languagetool-standalone/src/main/resources/third-party-licenses/README.txt). Не устанавливают единой лицензии данных. |
| `ru_grammar` | 1 | Заголовок RU XML: Yakov Reztsov, LGPL-2.1-or-later. Сохранять исходник, уведомления, лицензию и обозначать изменения при отдельном распространении. Не включён в выпуск. |
| `aot` | 11 | [Морфология](https://raw.githubusercontent.com/languagetool-org/languagetool/v6.8/languagetool-language-modules/ru/src/main/resources/org/languagetool/resource/ru/README.txt) и [орфография](https://raw.githubusercontent.com/languagetool-org/languagetool/v6.8/languagetool-language-modules/ru/src/main/resources/org/languagetool/resource/ru/hunspell/README.txt) указывают АОТ и LGPL. Для основных и ё-словарей, частот и тегов нужны точные исторические файлы, дополнения и инструкции сборки. |
| `en_grammar` | 1 | Заголовок XML: LGPL-2.1-or-later **и** фрагменты After the Deadline под GPL. Маркеры `ATD_to_collocation` и `ATD_VERBS_TO_COLLOCATION` не доказывают полноту границы. Издание смешанного файла не проверено. |
| `en_morphology` | 5 | Автоматы и теги из `english-pos-dict` 0.6. Встроенный POM указывает LGPL-2.1; нужна привязка условий источников к фактическим записям и версии исходников. |
| `en_spelling` | 2 | Орфография en-US из того же JAR. В `en_US.info` включены частоты, см. ниже. |
| `en_notices` | 4 | Встроенный POM и три уведомления. Сохранены без изменений при импорте. Сами по себе не заменяют перечень источников бинарных файлов. |
| `supplements` | 23 | Дополнения к морфологии, разрешения, запреты и варианты написания, включая вспомогательные списки других вариантов английского из архива. Права на отдельные вклады не подтверждены. |
| `phrases` | 3 | Английские многословные имена, регистр и общий список написаний. Оригинальные списки и производный индекс не поставляются. |
| `messages` | 2 | RU из поставки и EN из `languagetool-core.jar`. Переводы не перенесены в исходники. |

**Частоты.** README дистрибутива указывает для части словарей цепочку
Mozilla-B2G Gaia → Spell On It и [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/legalcode).
[Текущий сборщик английских данных](https://github.com/languagetool-org/english-pos-dict/blob/main/build-dicts-from-src.sh)
использует отдельный список частот en-US. Это не доказательство происхождения
всех частот именно в 0.6. Перед распространением определить соответствующую
версию, сохранить атрибуцию, ссылку на лицензию и источник, указать изменения.
Не приписывать эту лицензию всей английской базе или частотам АОТ.

**Уведомления EN.** [POS](https://raw.githubusercontent.com/languagetool-org/languagetool/v6.8/languagetool-language-modules/en/src/main/resources/org/languagetool/resource/en/pos-readme.txt)
различает Moby (public domain) и WordNet 1.6 (уведомление, условия и отказ от
гарантий на копиях, без использования имени Princeton в рекламе).
[12dicts](https://raw.githubusercontent.com/languagetool-org/languagetool/v6.8/languagetool-language-modules/en/src/main/resources/org/languagetool/resource/en/12dicts-readme.html)
содержит исключения, в том числе 2of12inf.
[AGID](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-language-modules/en/src/main/resources/org/languagetool/resource/en/agid-readme.txt#L201-L317)
требует сохранения уведомлений в копиях и документации, а также проверки
условий компонентов, включая ENABLE и UK Advanced Cryptics Dictionary.
Для оценки нужна прослеживаемость конкретной сборки, не только название JAR.

## Original work and compatibility

* Rust CFSA2 reader, suffix codec, graph search, predicates, renderer, HTTP
  glue, measurements and tests are new implementations. No vendor source,
  model, third-party dictionary, upstream resource file, collection of examples or
  generated lookup table is checked in. The synthetic test sentences are authored
  for these tests, not transcripts. Short everyday phrases may also occur in
  annotated inputs; review provenance before release.
* Format reference: [Morfologik](https://github.com/morfologik/morfologik-stemming)
  (2.1.7 in the distribution, BSD-3-Clause). Only the unnumbered CFSA2
  variant with a 32-byte label table and SUFFIX encoding is supported.
  No Java code or library is linked. If including upstream code later,
  retain copyright, license and disclaimer, including in binary notices.
* Behavioral references: [LanguageTool 6.8](https://github.com/languagetool-org/languagetool/tree/v6.8),
  BaseTagger, EnglishTagger, RussianTagger, BaseSynthesizer, XML schema,
  HTTP reply fields and observed rule behavior. LGPL-2.1-or-later headers
  on these classes; review equivalence and any derivative work before
  release. No permission to relicense upstream content is assumed.
  Messages are read from local bundles; the article explanation is original.
  Для фильтров также сверялись с поведением
  [AbstractNewYearDateFilter](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-core/src/main/java/org/languagetool/rules/AbstractNewYearDateFilter.java),
  [AbstractNumberInWordFilter](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-core/src/main/java/org/languagetool/rules/AbstractNumberInWordFilter.java),
  [AdverbFilter](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-language-modules/en/src/main/java/org/languagetool/rules/en/AdverbFilter.java)
  и [MultitokenSpellerFilter](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-core/src/main/java/org/languagetool/rules/spelling/multitoken/MultitokenSpellerFilter.java).
  Код этих классов не включён. Индекс имён, отбор вариантов и обработка
  контекста реализованы в Rust самостоятельно, без новых зависимостей.
* `languages/{ru,en}/disambiguation.xml`, группировка, разрешение конфликтов,
  порядок подсказок и проверка повтора предложений — собственная реализация
  LanguageRule, LGPL-2.1-or-later. Для сопоставления механизмов изучены
  [контекстные правила](https://dev.languagetool.org/developing-a-disambiguator.html),
  [русская](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-language-modules/ru/src/main/java/org/languagetool/chunking/RussianChunker.java)
  и [английская](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-language-modules/en/src/main/java/org/languagetool/chunking/EnglishChunker.java)
  группировка и [поиск замен](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-core/src/main/java/org/languagetool/rules/spelling/morfologik/MorfologikSpellerRule.java)
  в LanguageTool 6.8. Код, XML снятия неоднозначности, учебные данные и
  модели OpenNLP из дистрибутива не перенесены в репозиторий или образ.
* Действия и ограничения прохода реализованы в Rust. При сверке формата
  использовались [PatternToken](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-core/src/main/java/org/languagetool/rules/patterns/PatternToken.java)
  и [DisambiguationPatternRuleReplacer](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-core/src/main/java/org/languagetool/tagging/disambiguation/rules/DisambiguationPatternRuleReplacer.java)
  версии 6.8. [Диагностика](tools/audit_context.py) работает только с проверенным
  архивом 6.8, без установки внешних `resource/{ru,en}/disambiguation.xml`.
  SHA-256 этих файлов соответственно:
  `088da5e49938e7f4b1251e4de29de059822ab7e9fc299b07fbeca970b73d0f18`,
  `79dc93188b002f0d017ba5831758b290f7925b618b58ece37371b3892ee81f61`.
  Файлы, встроенные примеры и объявления сущностей остаются внешними;
  проверка на совместимость не разрешает их распространение. Не включайте
  их в исходники или образ без отдельной проверки условий для каждого файла.
* Russian compound model: independently authored morphological constraints
  and a small vocabulary of colour terms. Normative references:
  [adjective spelling](https://gramota.ru/biblioteka/spravochniki/pravila-russkoy-orfografii-i-punktuatsii/imena-prilagatelnye-2200),
  [appositions](https://gramota.ru/spravka/vopros/311265),
  [paired forms](https://orthographia.ru/orfograf_uk.php?oid=5108).
  No extracted reference corpus or normative text is included.
* The English derivation checks, name-component index, local syntactic
  relations and synthetic regression cases are original LGPL-2.1-or-later
  code. Behavioral comparisons:
  [English speller](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-language-modules/en/src/main/java/org/languagetool/rules/en/AbstractEnglishSpellerRule.java)
  and [component checks](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-core/src/main/java/org/languagetool/rules/spelling/morfologik/MorfologikSpellerRule.java)
  in LT 6.8. No Java source or generated index is included.
* Дополнительные ориентиры для сравнения поведения 6.8:
  [разбор английского контекста](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-language-modules/en/src/main/java/org/languagetool/tagging/en/EnglishHybridDisambiguator.java),
  [русская орфография](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-language-modules/ru/src/main/java/org/languagetool/rules/ru/MorfologikRussianSpellerRule.java)
  и [дефисные сочетания](https://github.com/languagetool-org/languagetool/blob/v6.8/languagetool-language-modules/ru/src/main/java/org/languagetool/rules/ru/RussianCompoundRule.java).
  Проверки границ, ролей в сочетаниях, имён, склонения и синтетические
  регрессии — собственные материалы LanguageRule, LGPL-2.1-or-later.
  Файлы сегментации, модели OpenNLP и список `compounds.txt` не переносились.
* Keep data replaceable. Do not include ambiguous assets. Check project name availability,
  author metadata, all history, notices and source availability before release.
* CI references [actions/checkout v7.0.1](https://github.com/actions/checkout/releases/tag/v7.0.1)
  by commit for repositories with either Git object format. The action is not vendored.

### Самостоятельная реализация и тестовые материалы

| Компонент | Происхождение и версия | Границы использования |
|---|---|---|
| Ядро, HTTP, импортёр, документация | Собственная реализация LanguageRule 0.1.0, LGPL-2.1-or-later | Код не содержит дистрибутивов или сторонних словарей |
| Интерпретатор, морфология, календарные и языковые фильтры | Реализация на Rust по структурам данных/параметрам правил 6.8, собственные эвристики разбора и согласования | Имена фильтров — ключи совместимости. Это не копия классов и не гарантия эквивалентности. Проверить возможную производность до публикации |
| Пакет xx, синтетические тесты, примеры в руководстве, расширения ru/rules | Оригинальные материалы LanguageRule, LGPL-2.1-or-later | Не требуют отдельного набора 6.8 для распространения исходного кода; правила ru проверяются вместе со словарями |
| `languages/{ru,en}/rules/usage.xml`, `languages/en/rules/complements.xml`, `src/agreement.rs`, `src/agreement/`, `src/checker/resolve.rs` | Собственные шаблоны, ограничения, приоритеты и алгоритмы LanguageRule, LGPL-2.1-or-later. Идентификаторы совместимости относятся к архиву 6.8 | В Git нет выгрузок сторонних правил, таблиц приоритетов или внешних словарей |
| `tests/prose.tsv`, `tests/validation.tsv` | 64 + 48 собственных синтетических пар LanguageRule, версия 1, LGPL-2.1-or-later | Придуманные предложения, не цитаты из книг, не выгрузки пользовательских данных или примеров 6.8 |
| `tests/transfer.tsv` | Ещё 40 собственных синтетических пар LanguageRule, версия 1, LGPL-2.1-or-later | Проверка переноса на новые предложения, без переноса данных из архива или внешних текстов |
| `tests/holdout.tsv` | Вторая контрольная выборка: 60 новых синтетических пар LanguageRule, LGPL-2.1-or-later | Составлены для этой проверки, без внешнего корпуса, данных клиентов или примеров 6.8 |
| `tests/generalization.tsv` | Третья контрольная выборка: 64 собственные синтетические пары LanguageRule, LGPL-2.1-or-later | По 16 сходных конструкций и 16 других предложений на язык. Без выгрузки данных или примеров из архива |
| `tests/preview.tsv` | Четвёртая контрольная выборка: 48 собственных синтетических пар LanguageRule, LGPL-2.1-or-later | По 8 похожих конструкций и 16 других примеров на язык. Не использует внешние тексты и примеры из архива |
| `tests/acceptance.tsv` | Пятая контрольная выборка: 32 собственные синтетические пары LanguageRule, LGPL-2.1-or-later | Вымышленные предложения для проверки переноса, по 16 на язык. Без пользовательских текстов или чужих коллекций |
| `tests/field.tsv` | Шестая выборка: 48 собственных синтетических пар LanguageRule, LGPL-2.1-or-later | На язык по 10 проверок переноса и 14 других примеров. Без выгрузок правил, пользовательской прозы и чужих корпусов |
| `tests/frontier.tsv` | Седьмая выборка: 60 собственных синтетических пар LanguageRule, LGPL-2.1-or-later | По 12 похожих конструкций и 18 других предложений на язык. Без внешних примеров или рукописей |
| `tests/bridge.tsv` | Восьмая выборка: 64 собственные синтетические пары LanguageRule, LGPL-2.1-or-later | По 12 родственных конструкций и 20 других пар на язык. Без внешних примеров или рукописей |
| `tests/crossing.tsv` | Девятая выборка: 64 собственные синтетические пары LanguageRule, LGPL-2.1-or-later | По 12 родственных конструкций и 20 других пар на язык. Без внешних примеров или рукописей |
| `tests/sieve.tsv` | Десятая выборка: 80 собственных синтетических пар LanguageRule, LGPL-2.1-or-later | На каждый язык 12 близких и 28 других конструкций; без внешних данных, не независимая человеческая разметка |
| `tests/contrast.tsv` | 24 собственные синтетические пары LanguageRule, LGPL-2.1-or-later | Придуманы отдельно от разработки правил, по 12 на язык. Имена, дефис, сокращения и диалоги. Не человеческая разметка и не примеры внешнего корпуса |
| `tests/scope.tsv` | 32 собственные синтетические пары LanguageRule, LGPL-2.1-or-later | Подготовлены после фиксации движка без просмотра реализации и выдачи. По 16 на язык, отдельно от внешних данных. Имена вымышлены |
| `tests/frames.tsv` | 32 собственные синтетические пары LanguageRule, LGPL-2.1-or-later | Составлены без просмотра реализации и результатов; имена, сложные слова, смешение слов, грамматика и пунктуация. Не редакторская экспертиза |
| `tests/casing.tsv`, `tests/meaning.tsv`, `tests/context_lab.py`, `examples/word_pairs.rs` | Собственные примеры, список пар и эксперимент LanguageRule, LGPL-2.1-or-later | Отдельно от основного продукта. В Git не включены внешние предложения, индексы, списки пар LT или модели |
| `src/word_choice.rs`, `src/word_choice/rules.rs` | Собственные направленные признаки и ограничения RU/EN, LGPL-2.1-or-later | В сервис не встроены данные статистического эксперимента, фразы и частоты Tatoeba или пары из LT |
| `tests/selection.tsv`, `tests/fifth.py`, `tests/context_controls.py`, `tests/scale_pairs.py` | Собственные синтетические примеры и измерители LanguageRule, LGPL-2.1-or-later | Внешние данные только по явному запросу для локальной оценки. Сторонние тексты и извлечённые при замере списки не включены |
| `tests/lantern.tsv`, `tests/lantern-typos.tsv`, `tests/sixth.py`, `tests/word_audit.py` | Собственные 32 подмены, 12 опечаток, 36 контрольных текстов и измерители LanguageRule, LGPL-2.1-or-later | Синтетические примеры составлены отдельно от разработки правил. Внешние тесты используют только перечисленные ниже источники, без включения текстов или производных данных в Git |
| `tests/ridge.tsv`, `tests/ridge-typos.tsv`, `tests/seventh.py`, `tests/paired_paragraphs.py` | 32 подмены, 16 опечаток, 44 контрольных текста и инструменты седьмой проверки, оригинальные материалы LanguageRule, LGPL-2.1-or-later | Синтетические примеры подготовлены отдельно, без просмотра кода и результатов. Нагрузочная проверка использует прежние собственные примеры |
| `tests/summit.tsv`, `tests/summit-typos.tsv`, `tests/summit-controls.tsv`, `tests/eighth.py`, `tests/xml_default.py` | Восьмая проверка: 64 подмены, 20 опечаток, 56 контрольных текстов и инструменты, оригинальные материалы LanguageRule, LGPL-2.1-or-later | Примеры подготовлены отдельно от разработчиков правил, на заданных направлениях, без доступа к реализации и прежним фразам. Проверка XML использует только локальный импорт, без записи примеров |
| `tests/snow.tsv`, `tests/snow-controls.tsv`, `tests/name_controls.py` | Отдельная финальная серия восьмой проверки: 64 подмены и 56 контрольных текстов, оригинальные материалы LanguageRule, LGPL-2.1-or-later | Новый независимый составитель, без доступа к коду или примерам. Дополнительный скрипт проверяет сочетания с дефисом и регистр на неизменённых строках закреплённых архивов Tatoeba только локально |
| `tests/xml_controls.py`, `tests/test_xml_controls.py`, `tests/token_precision.rs` | Собственные измерители и регрессии LanguageRule, LGPL-2.1-or-later | Из сторонней грамматики в тесте сравнения только SHA-256 файлов LT 6.8. Тексты XML-примеров читаются локально, в Git не входят |
| `src/word_choice/frames.rs`, `src/word_choice/rules.rs`, `tests/word_choice.rs`, `tests/english_precision.rs` | Собственные алгоритмы, признаки контекста и примеры LanguageRule, LGPL-2.1-or-later | Не порт чужих фраз, правил или статистических моделей. Данные для морфологии и орфографии поставляются отдельно |
| `tests/compare_edits.py`, дополнительные регрессии и измерения | Собственный код, разметка и примеры LanguageRule, LGPL-2.1-or-later | Формат локальной оценки и источники методики описаны в [руководстве](docs/quality-method.md). Чужие датасеты, ответы серверов и код сторонних оценщиков не включены |
| `tests/homographs.rs` и контекстные регрессии | Собственные синтетические предложения, LGPL-2.1-or-later | Сопоставлены разные леммы или теги одной словоформы; нет внешнего корпуса |
| Измерения воспроизведения | Чтение примеров непосредственно из внешних XML 6.8 | В отчётах только метрики и идентификаторы, сами предложения не поставляются |
| `tests/compare_lt.py` и `tests/lt68.properties` | Собственные сравнение и настройки эталона, LGPL-2.1-or-later | Только синтетические пары и два уже запущенных сервера на loopback. LanguageTool 6.8 и JRE не входят в проект и не нужны для его сборки и CI. Для контрольного замера отдельно использовался Temurin 17 JRE; образ, архив и ответы API не распространяются |
| Профиль independent | То же ядро и искусственный пакет xx, без архива 6.8 | Для образа всё равно проверить лицензии Rust-зависимостей и компонентов ОС |

Для новых ресурсов проверяйте происхождение отдельно; лицензия кода не
переопределяет условия других авторов. Для регрессий предпочтительны
самостоятельно составленные пары. Короткие обиходные выражения в тестах
могут совпадать с примерами внешних правил.

Для проверки написаний сопоставляли поведение с материалами Грамоты:
[пол- и полу-](https://gramota.ru/uchebnik/pravila/pol-polu),
[частицы](https://gramota.ru/biblioteka/spravochniki/pravila-russkoy-orfografii-i-punktuatsii/sochetaniya-s-chastitsami),
[не с глаголами и деепричастиями](https://gramota.ru/uchebnik/pravila/ne-s-glagolami-i-deeprichastiyami),
[класть и положить](https://gramota.ru/spravka/vopros/262866)
и [указателем Розенталя для «по-над»](https://old-rozental.ru/orfograf_uk.php?oid=2813).
Тексты справочников не входят в репозиторий.

## External evaluation inputs

Only the original [evaluation code](tests/external.py), synthetic unit tests,
hashes and [aggregate metrics](docs/metrics.md) are included. These external
datasets are **not** covered by the project license. Opt-in local evaluation
only: no copies or adaptations in Git, build, image, CI or service. We select,
filter and frame word pairs and artificially corrupt selected sentences in
memory. No endorsement by dataset authors is implied.

* Russian spelling: Kseniia Varlamova, Ildar Khabutdinov, Andrey Grabovoy,
  [Open access dataset for Spelling Correction in Russian, v1](https://data.mendeley.com/datasets/mpwdrr6y3v/1),
  DOI 10.17632/mpwdrr6y3v.1, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  Only `test_pairs.csv`, SHA-256 `b32c9866a6b69906950859a85a6966e319584dc58b3def0ecbe09274091824f4`.
* English spelling: Wikipedia contributors,
  [Lists of common misspellings/For machines, revision 1199637275](https://en.wikipedia.org/w/index.php?title=Wikipedia:Lists_of_common_misspellings/For_machines&oldid=1199637275),
  [contributors and history](https://en.wikipedia.org/w/index.php?title=Wikipedia:Lists_of_common_misspellings/For_machines&action=history),
  [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) under the
  [Wikimedia terms](https://foundation.wikimedia.org/wiki/Policy:Terms_of_Use).
  Raw revision SHA-256 `3b6a9290e5aaad968da7ec769a5174adb45247688ef7ae097fd2dd80237a3050`.
* Bilingual text: NLLB Team et al. (2022), Goyal et al. (2022),
  [original FLORES-200](https://github.com/facebookresearch/flores/blob/main/flores200/README.md),
  [license and full citations](https://huggingface.co/datasets/facebook/flores),
  [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).
  Public archive SHA-256 `b8b0b76783024b85797e5cc75064eb83fc5288b41e9654dabc7be6ae944011f6`,
  `devtest` for the first evaluation and `dev` for the second
  (`rus_Cyrl`, `eng_Latn` and source article metadata). The third
  combines the remaining articles from both splits, excluding URLs
  without fragments and both sides of pairs used in either language
  in previous evaluations.
* Russian corrections: [RLC-Test](https://github.com/Russian-Learner-Corpus/rlc-annotated/tree/c84fb2de7db3668c59cd8cda7f79642bc59d9ac3),
  © 2023 Russian-Learner-Corpus, [repository MIT license](https://github.com/Russian-Learner-Corpus/rlc-annotated/blob/c84fb2de7db3668c59cd8cda7f79642bc59d9ac3/LICENSE).
  The authors describe the [open annotated datasets](https://aclanthology.org/2024.lrec-main.1241/).
  First pass: `rlc_test.csv` (SHA-256 `e4b62126633bb99be364e74321657c94c2c04c5996e5f5d4895df0a1a1746f25`).
  For `--third` and `--fourth`, use the same public repository revision's
  [RLC-GEC sentence pairs](https://github.com/Russian-Learner-Corpus/rlc-annotated/blob/c84fb2de7db3668c59cd8cda7f79642bc59d9ac3/sentences.csv),
  SHA-256 `2afd8fd075f8670ee7938e99e2efe033a4e038525c2bb50c1e471e410926be3d`.
  Exclude RLC-Test strings and any documents recognized through them,
  skip unresolved corrections, keep one pair per document.
  Document keys are used in memory for deduplication only. Do not
  fetch the separate documents and author metadata or RULEC-GEC. We do not infer a
  separate right to republish individual authors' texts from a software license.
* English corrections: Roman Kovalchuk, Mariana Romanyshyn, Petro Ivaniuk,
  [WikiEdits-MultiGEC](https://huggingface.co/datasets/lang-uk/WikiEdits-MultiGEC/tree/e97c87e8caa49c12999cdf498252406a2115eae2),
  [dataset card](https://huggingface.co/datasets/lang-uk/WikiEdits-MultiGEC) lists MIT.
  Wikipedia contributors' underlying text remains subject to
  [Wikimedia terms](https://foundation.wikimedia.org/wiki/Policy:Terms_of_Use)
  and [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/),
  not just MIT. Main Parquet SHA-256 `eddfa760c48d4c248709a6e7e842eb87d1fee426956c50baf4c56912be10029b`.
  We test English edits only. No redistribution; for any future reuse,
  recover page histories and author credits and review third-party rights.
* Optional local Parquet reader: [DuckDB Python 1.4.4](https://pypi.org/project/duckdb/1.4.4/),
  © 2018–2025 Stichting DuckDB Foundation, [MIT](https://github.com/duckdb/duckdb/blob/v1.4.4/LICENSE).
  The linux/amd64 CPython 3.13 wheel is hash-pinned in the separate
  `evaluation-reader` stage on python:3.13-slim-trixie. No runtime, crate or
  regular CI dependency. Do not publish this image. Audit bundled components
  and include applicable copyright and permission notices before redistribution.

The separate [word-pair experiment](tests/context_lab.py) uses [Tatoeba
contributors' weekly text exports](https://tatoeba.org/en/downloads)
dated 2026-12-19 (CC BY 2.0 FR; a subset is also available under CC0).
See [terms](https://tatoeba.org/en/terms_of_use) and
[attribution conditions](https://creativecommons.org/licenses/by/2.0/fr/).
The [Russian](https://downloads.tatoeba.org/exports/per_language/rus/)
and [English](https://downloads.tatoeba.org/exports/per_language/eng/)
files `rus_sentences.tsv.bz2` and `eng_sentences.tsv.bz2` are pinned by
length and SHA-256 in [the explicit opt-in runner](tests/context_lab.py).
Only aggregate results are reported. No corpus in CI, no text, author
metadata or trained index in the repository, application or images.
Check contributor attribution, modification notices and underlying rights
before any redistribution. This is not a relicensing of the source texts.

The [optional Parallel UD test](tests/independent_corpus.py) uses only
the Wikipedia sentence IDs and original text fields from the test split
of Universal Dependencies PUD r2.19. Credits and terms: Wikipedia
contributors, DFKI, Google and the UD teams (Uszkoreit et al., see the
full [Russian](https://github.com/UniversalDependencies/UD_Russian-PUD/blob/r2.19/README.md)
and [English](https://github.com/UniversalDependencies/UD_English-PUD/blob/r2.19/README.md)
credits). [RU licence](https://github.com/UniversalDependencies/UD_Russian-PUD/blob/r2.19/LICENSE.txt)
and [EN licence](https://github.com/UniversalDependencies/UD_English-PUD/blob/r2.19/LICENSE.txt):
[CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/).
Google disclaims ownership of the underlying texts and translations;
no warranty. Check original rights, attribution, licence links, changes
and share-alike obligations before any redistribution. Revisions, sizes
and SHA-256 are pinned in the runner. No news examples, training or
redistribution. Single-letter deletions are performed in memory only.
The script and synthetic unit tests are original LGPL-2.1-or-later code.

The [human edits test](tests/natural.py) and [later draws](tests/eighth.py)
reserve previous samples before selecting additional records. Later
injections use disjoint RLC-GEC and WikiEdits targets instead of FLORES-200.
The [multi-edit evaluation](tests/reference_edits.py) uses the same verified
RLC-GEC and English WikiEdits files in memory, excluding past selection
pools and previously used Russian documents. It compares possible subsets
of aligned changes locally. Only aggregate results are published.
This runner, the English phrase and scope logic, spelling ranking, name
and notation checks and their synthetic tests are original LanguageRule
code (LGPL-2.1-or-later); no new model or external word list is shipped.
The additional English controls use the same pinned exports. The POS
index, compound context checks, loopback health probe and synthetic
soak driver are original project code under the same license. The soak
driver only uses the project's own regression phrases.
Scaling, shape and word-choice controls use the Tatoeba exports only for
local evaluation. The optional `name_controls.py --swaps` creates
single transpositions in memory only. Neither altered sentences nor
their corrections are distributed. Test directions come from our own rules. The optional
[XML comparison](tests/xml_default.py) reads a local import and uses
only loopback HTTP. The [metrics](docs/metrics.md) contain aggregate
counts, not sentences, annotations or server responses.
No third-party data or adaptations are checked in. Local statistical
evaluation only. Do not use it for private or otherwise restricted material.

If sharing data separately, retain credit, source and license links, notices
and identify modifications; adaptations of BY-SA material must stay under
the same or a compatible license. Do not impose additional restrictions.
Review underlying rights, privacy and access conditions separately. Not used:
[RULEC-GEC](https://github.com/arozovskaya/RULEC-GEC) requires an agreement
to obtain the data; [JFLEG](https://github.com/keisks/jfleg) has a noncommercial
restriction. No requests for access were made.

## Local input inventory

Pinned archive: [Maven Central](https://repo.maven.apache.org/maven2/org/languagetool/languagetool-standalone/6.8/),
SHA-256 `f04aecf37e35ef17d44b336da9668a5a3a871edd14bd83a766a7e110b9ebcd21`.
Review COPYING.txt, README.md, third-party-licenses/README.txt **and** per-file
headers. Do not presume the entire distribution uses the top-level license.
The local importer keeps these notices under /data. For any future permitted
LGPL distribution retain notices, license, corresponding source and
modification/replacement rights; review the exact version and delivery method
against [the license](https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html).

| Input (6.8 unless specified) | Origin / terms observed | Release decision |
|---|---|---|
| ru/russian*.dict, tags, hunspell/ru_RU*.dict, frequencies | [AOT](https://github.com/sokirko74/aot) (project currently identifies LGPL-2.1), conversions by Yakov Reztsov; [6.8 spelling notice](https://raw.githubusercontent.com/languagetool-org/languagetool/v6.8/languagetool-language-modules/ru/src/main/resources/org/languagetool/resource/ru/hunspell/README.txt) and .info state LGPL | local only; verify historical source snapshot, additions and notices |
| ru/grammar.xml and examples | Yakov Reztsov; header LGPL-2.1-or-later | local only; retain source and notices |
| en/grammar.xml and examples | Daniel Naber, Marcin Miłkowski and contributors; LGPL-2.1-or-later header **also identifies GPL portions from After the Deadline** | blocked; identify portions, exact versions and combination terms or exclude |
| en/english*.dict, tags, hunspell/en_US.dict | [english-pos-dict](https://github.com/languagetool-org/english-pos-dict) 0.6 embedded POM says LGPL-2.1; input lineage needs separate review | blocked; POM alone insufficient |
| en/multiwords.txt, en/specific_case.txt, spelling_global.txt | Списки написаний из архива 6.8 (пути ниже); происхождение отдельных записей и условия распространения не подтверждены | только для локальной проверки, публикация списков и производного индекса заблокирована |
| en/pos-readme.txt, agid-readme.txt, 12dicts-readme.html | Moby public domain, Princeton WordNet notice and disclaimer, AGID composite lists including unrestricted redistribution and prominent notice requirements, 12dicts acknowledgements and exceptions | retain verbatim notices locally; map actual contributors to binaries before distribution |
| added/removed, spelling/ignore/prohibit, language-variant lists and message bundles | LT resources; individual contributions / translations not independently cleared | no redistribution; audit separately |
| local builds, containers, results | Official rust:1.90-slim-bookworm, debian:bookworm-slim, python:3.13-slim-trixie (build only); multiple Debian, Python and toolchain licenses incl. GPL with exceptions | local only; no bundled image release. Pin digests, inventory OS packages, sources and notices for each target before shipping |

## Language pack boundary

Контрольные суммы SHA-256 текстовых ресурсов для индекса имён внутри архива 6.8.
Пути указаны относительно `org/languagetool/resource/`. Списки не копируются
в репозиторий. При загрузке английской орфографии создаётся индекс фраз,
а для полной проверки — также индекс ролей компонентов (имя, фамилия,
географическое название). Для русского пакета общий список
`spelling_global.txt`, установленный в каталоге `en/`, необязателен.
Сам по себе морфологический анализ его не загружает. Индексы существуют
только в памяти; этот способ импорта не снимает ограничений на распространение.

* `en/multiwords.txt` — `969a01138b389c71500606bed85f2330426a4bb8ae30c31215afc124bce6bd17`
* `en/specific_case.txt` — `aa82462f1dcdee4afa873e818911aab45b88f8edda0b830b295b3c416cfce53f`
* `spelling_global.txt` из `libs/languagetool-core.jar` — `5d60620185f07c751eff8dfcee31ebc7071fbb945fdb0d4502594de21ca4a4df`

The license field in each manifest covers original contributions in that
directory only. It does not relicense imported material. The default en-US
and ru-RU packs are enabled for local use, including local testing of the
separate 6.8 resources. This is not a decision to distribute their contents.
The hashes of the original XML entries observed in the pinned archive are:

* ru: `e9bfa390cc417b07a72a762b14097451892355172d65dbe80e979251da2647ec`
* en: `25706320a5e186582ef62d53e6676f023602d71a14d38e73ed7632a8ccdf4d78`

The [Russian grammar header](https://raw.githubusercontent.com/languagetool-org/languagetool/v6.8/languagetool-language-modules/ru/src/main/resources/org/languagetool/rules/ru/grammar.xml)
has no corresponding GPL rider. The English XML itself names GPL material,
including attributed collocation rules. [After the Deadline](https://open.afterthedeadline.com/)
links to GPL, calls its [server GPL v2](https://open.afterthedeadline.com/download/download-source-code/),
and specifically distinguishes [bootstrap data licenses](https://open.afterthedeadline.com/download/bootstrap-data/).
The server license does not establish the provenance of every rule.
GPL does not prohibit version control. Before redistributing this particular
mixed file, establish which terms apply, preserve source, notices and license
texts and check the combined work. Do not simply relabel all XML as LGPL.

## Rust dependency audit

Cargo.lock fixes all 30 registry package versions and checksums. The following
groups were read from the resolved manifests, including build-only packages.
No vendoring. Preserve required license texts and notices for distributions;
review included data and generated tables before shipping.

* MIT OR Apache-2.0 (incl. equivalent order or slash syntax): ascii 1.1.0,
  cfg-if 1.0.5, chunked_transfer 1.5.0, core_detect 1.0.0, form_urlencoded
  1.2.3, httpdate 1.0.4, itoa 1.0.19, log 0.4.35,
  multiversion_no_op 1.0.0, percent-encoding 2.3.2, proc-macro2 1.0.107,
  quote 1.0.47, regex 1.13.2, regex-automata 0.4.19, regex-syntax 0.8.12,
  roxmltree 0.21.3, rustversion 1.0.23, scopeguard 1.2.0, serde 1.0.230, serde_core 1.0.230
  and serde_derive 1.0.230, serde_json 1.0.157, simdutf8 0.1.5, syn 3.0.10,
  tiny_http 0.12.0.
* MIT OR Unlicense: aho-corasick 1.1.5, memchr 2.8.4. MIT: zmij 1.0.23.
* encoding_rs 0.8.44: (Apache-2.0 OR MIT) AND BSD-3-Clause;
  unicode-ident 1.0.27: (MIT OR Apache-2.0) AND Unicode-3.0. Keep both
  applicable notice sets. Audit Rust standard library and linked libc too.

Alternatives assessed, not dependencies: [nlprule](https://github.com/bminixhofer/nlprule)
(MIT/Apache code, README describes 5.2-derived binaries, not a pinned 6.8
behavioral match); [spellbook](https://github.com/helix-editor/spellbook)
(MPL-2.0, Hunspell aff/dic rather than these Morfologik automata). Replacing
the source lexica or expanding through an unrelated stemmer would invalidate
the morphology comparison.
