# LanguageRule

[English documentation](Readme_EN.md) · Русский

Локальная проверка орфографии, грамматики и стиля на Rust

**Независимый проект, не официальный порт LanguageTool.** Поддерживает
отдельный импорт совместимых данных. Сторонние правила и словари не входят
в репозиторий. Условия для [исходников и данных](PROVENANCE.md) различаются.

Локальная проверка текста на Rust. Одно ядро можно вызывать из своей программы,
запускать как HTTP-сервис или дополнять языковыми пакетами. Приложение не отправляет
текст в облако, не обращается к другой проверялке и не требует Java ни при сборке,
ни при запуске. Работает на CPU.

**Статус: экспериментальная версия.** Есть два режима:

* **Собственные данные** — ядро работает с TSV-словарём и XML-правилами без скачивания
  ресурсов LanguageTool. Подходит для разработки или проверки правил своего проекта.
* **Русский и американский английский** — при локальной сборке импортируются данные
  из закреплённого архива 6.8. Реализация проверки своя; совместимость неполная.
  Результат всегда содержит `parity: false`. Не применяйте исправления автоматически.

[Контракт HTTP](docs/http.md) · [Пакеты](languages/README.md) ·
[Разработка и тесты](CONTRIBUTING.md) · [Качество и ресурсы](docs/metrics.md) ·
[Происхождение и ограничения](PROVENANCE.md) · [Проверка исходников](docs/release.md)

## Встроить в программу без сервера

Добавьте зависимость на локальную папку: `languagerule = { path = "../LanguageRule" }`.
Пример целиком, без БД, файлов и языковых ресурсов:

```rust
use languagerule::Checker;

fn main() -> std::io::Result<()> {
    let checker = Checker::from_text(
        "lumo\tlumo\tN:SG\nlumoi\tlumo\tN:PL\n",
        r#"<rules><category id="GRAMMAR" name="Согласование">
          <rule id="XX_NUMBER">
            <pattern><token>dai</token><marker><token postag="N:SG"/></marker></pattern>
            <message>Множественное число: <suggestion><match no="2" postag="N:PL"/></suggestion>.</message>
          </rule>
        </category></rules>"#,
    )?;
    let matches = checker.check("🙂 dai lumo.", &Default::default(), &Default::default())
        .map_err(std::io::Error::other)?;
    assert_eq!(matches[0].offset, 7);
    assert_eq!(matches[0].replacements[0].value, "lumoi");
    Ok(())
}
```

Для языков из каталога вместо `from_text` используйте `Packs::load`: он подключает
словарь, встроенные проверки адаптера и все расширения `rules/*.xml`.
`Lexicon::analyze` возвращает варианты разбора отдельного слова, `tokenize` —
контекстные разборы и группы слов. `Token::original_readings()` даёт варианты до
контекстного отбора. Внутри `Token` индексы байтовые, в выдаче `Checker` — UTF-16.

## Запустить локально

Понадобится Docker с BuildKit. Команды ниже для Linux/WSL, из корня репозитория.
Для первой сборки нужны сеть, базовые образы и зависимости из `Cargo.lock`.
Выберите **одну** сборку:

```sh
# Только ядро и маленький учебный пакет xx-XX. Никаких словарей из архива 6.8.
docker build --build-arg DATA=independent -t proof-independent .

# Или ru-RU и en-US, включая импорт проверенного по SHA-256 архива.
docker build -t proof-local:6.8 .
```

Во втором случае [импортёр](tools/import_resources.py) при сборке получает
архив LanguageTool 6.8 с [Maven Central](https://repo.maven.apache.org/maven2/org/languagetool/languagetool-standalone/6.8/).
Из него извлекаются словари, правила, вспомогательные списки, сообщения
и уведомления. [Проверяются](tools/check_resources.py) состав и контрольные
суммы 65 файлов. Java-классы не запускаются. На этапе вычитки ничего
скачивать не нужно. Для старого каталога данных повторите импорт в новую
папку: словарю многословных имён нужны три дополнительных файла.

Запуск второго варианта (для первого замените имя образа на `proof-independent`):

```sh
docker run --rm --read-only --cpus=.6 --memory=544m --memory-swap=768m \
  -e PROOF_BIND=0.0.0.0 -e EXPERIMENTAL_PARTIAL_CHECK=1 \
  -p 127.0.0.1:8010:8010 -p 127.0.0.1:8011:8011 proof-local:6.8
```

Лимиты взяты для воспроизводимости проверок, а не как минимальные требования.
Для сокращения памяти загрузите только нужный язык: `-e PROOF_LANGUAGES=ru`.
Для работы только со словоформами добавьте `--morphology-only` **после** имени
образа: в этом режиме не компилируется грамматика и не открывается порт 8010.

Проверка готовности полного сервиса изнутри контейнера:
`docker exec <имя> languagerule --healthcheck`. Она опрашивает оба порта
для каждого загруженного языка, без повторной загрузки словарей.
При отключённой вычитке команда завершается с ошибкой.

В другом терминале:

```sh
curl -sG http://127.0.0.1:8011/forms --data-urlencode language=en --data-urlencode word=children
curl -s http://127.0.0.1:8010/v2/check --data-urlencode language=ru-RU \
  --data-urlencode 'text=Вот красно-желтая ткань.' --data-urlencode yo=consistent
curl -s http://127.0.0.1:8010/v2/check --data-urlencode language=en-US \
  --data-urlencode "text=They didn't went there."
curl -s http://127.0.0.1:8010/v2/check --data-urlencode language=ru-RU \
  --data-urlencode 'personalWords=Лунолесье,светокрыл' --data-urlencode 'text=Вот и Лунолесье.'
```

Персональные написания действуют только на один запрос, без записи на диск.
По умолчанию HTTP не выдаёт дополнительные XML-советы с тегом `picky`.
Для прежнего полного режима передайте `level=picky`. В библиотеке
`Checker::check` и `check_with_yo` сохранили полный режим; для обычного
HTTP-уровня вызовите `check_with_options` с `CheckLevel::Default`.
Независимо от уровня можно добавить `wordChoice=strict` для RU/EN
(`Checker::check_with_word_choice` с `WordChoice::Strict`).
Это отдельная категория `WORD_CHOICE`, не автозамена. Например, в
«Она сварила куриный сук» предлагается «суп». По умолчанию отключена.
Для учебного пакета: `language=xx-XX` и `text=dai lumo.` без `personalWords`.
**Не открывайте порты в интернет**: сервис не реализует аутентификацию или TLS.
См. [границы доверия и порядок сообщения о проблемах](SECURITY.md).

### Длительная проверка сервиса

Для RU/EN и Docker с cgroup v2: `python3 -B tests/soak.py --image proof-local:6.8 --seconds 43200`.
Запускается один временный контейнер с лимитом 256 МиБ без swap.
Нужны два свободных соседних порта localhost (по умолчанию 24870 и 24871,
первый меняется через `--port`). Два клиента проверяют вычитку длинных и
коротких синтетических фраз, смещения UTF-16, словарь, изоляцию пользовательских
слов и отказы на некорректный ввод. В процессе выводятся оконные задержки
и накопительные счётчики, в конце успех обозначается строкой `soak complete`
и кодом 0. Пауза между парами запросов ограничивает нагрузку: это проверка
стабильности, не максимальной пропускной способности.

## Из чего состоит проверка

1. Разбиение на предложения и токены с сохранением исходных позиций, включая
   апострофы, инициалы, некоторые сокращения и десятичные дроби.
2. Морфологический словарь, отбор вариантов по контексту и эвристические группы слов.
3. XML-правила: контекст, исключения, согласование признаков, генерация форм
   для подсказок. Фильтры реализованы на Rust, а не загружаются как исполняемый код.
4. Алгоритмические правила: орфография, повторы, пробелы, регистр, скобки и кавычки,
   английские артикли и другие проверки. В русском отдельно обрабатываются «ё»,
   цветовые сочетания и согласованные приложения: «красно-жёлтый», «человеку-вампиру».
5. Выбор между пересекающимися замечаниями, удаление одинаковых замен
   и перевод диапазонов в UTF-16. Правки сравниваются с учётом неизменённого
   контекста: разные выделения могут давать одно и то же предложение.

## Проверка сборки

Без скачивания архива 6.8 доступны тесты ядра, исполняемый пример Rust,
проверка документации и HTTP с учебным словарём:

```sh
docker build --target core-test -t proof-core-test .
docker build --build-arg DATA=independent -t proof-independent .
python3 -B tests/service.py --independent
```

Для полноценного набора проверок с внешними ресурсами RU/EN:

```sh
docker build --target test -t proof-test .
docker build -t proof-local:6.8 .
python3 -B tests/service.py
python3 -B tests/prose.py --require-clean --min-fixes 32 --min-first 30
python3 -B tests/prose.py --corpus validation --require-clean --min-fixes 24 --min-first 24 --details
python3 -B tests/prose.py --corpus transfer --require-clean --min-fixes 20 --min-first 20 --details
python3 -B tests/prose.py --corpus holdout --min-fixes 30 --min-first 29 --max-alerts 1 --details
python3 -B tests/prose.py --corpus generalization --require-clean --min-fixes 32 --min-first 32 --details
python3 -B tests/prose.py --corpus preview --min-fixes 24 --min-first 24 --max-alerts 1 --details
python3 -B tests/prose.py --corpus acceptance --min-fixes 16 --min-first 16 --max-alerts 1 --details
python3 -B tests/prose.py --corpus field --min-fixes 24 --min-first 23 --max-alerts 1 --details
python3 -B tests/prose.py --corpus frontier --min-fixes 30 --min-first 29 --require-clean --details
python3 -B tests/prose.py --corpus bridge --require-clean --min-fixes 32 --min-first 31 --details
python3 -B tests/prose.py --corpus crossing --require-clean --min-fixes 32 --min-first 31 --details
python3 -B tests/prose.py --corpus sieve --require-clean --min-fixes 40 --min-first 39 --details
python3 -B tests/prose.py --corpus contrast --require-clean --min-fixes 12 --min-first 11 --details
python3 -B tests/prose.py --corpus scope --min-fixes 16 --min-first 15 --max-alerts 1 --details
python3 -B tests/prose.py --corpus frames --min-fixes 8 --min-first 8 --max-alerts 6 --details
docker run --rm --network=none proof-local:6.8 --coverage
```

Синтетические пары служат для регрессий. Каждый пример проверяется дважды:
с ошибкой и после исправления. Оцениваем восстановление всей фразы
и отдельно — замечания на правильной стороне. Это не оценка произвольной
прозы. См. [методику](docs/quality-method.md) и [текущие значения](docs/metrics.md).

Дополнительно можно сравнить два уже запущенных локальных сервиса:

```sh
python3 -B tests/compare_lt.py --reference-port 8081 --candidate-port 8010 --corpus all
python3 -B tests/compare_edits.py --reference-port 8081 --candidate-port 8010 --sieve --latency
```

Первый порт — отдельный эталонный LanguageTool 6.8, второй — LanguageRule.
Команды передают только синтетические фразы на `127.0.0.1`. Они не скачивают
и не запускают сервисы. Вторая команда учитывает только первый вариант,
штрафует за лишние замечания и показывает парные интервалы по языкам.
Эталон не нужен для библиотеки, Docker-сборки и CI.

Подробности, запуск без Docker и добавление собственных проверок — в
[руководстве разработчика](CONTRIBUTING.md).

## Лицензия

Собственный код, документация и синтетические тесты LanguageRule — [GNU LGPL
2.1 или более поздней версии](LICENSE), без гарантии. Это **не лицензия на
сторонние данные**. Они не включены в Git. Образы, словари и внешняя
грамматика не распространяются проектом. Перед передачей своей сборки проверьте
[реестр источников и ограничений](PROVENANCE.md).
