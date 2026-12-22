# Исторические замеры — данные 6.8

**Это предыдущие версии.** После расширения XML, морфологии и фильтров
потребление памяти изменилось. Не используйте прежнюю оценку 160 МиБ для
новой версии. Актуальная методика, покрытие и короткий контрольный прогон —
в [отчёте о контекстном разборе](docs/context.md). [Методика сравнения](docs/coverage.md).

Для **текущей** сборки `proof-local:6.8` укажите лимит явно:

```sh
python3 -B tests/resources.py --memory 256 --seconds 45
```

Команды и таблицы ниже относятся к более ранним версиям.

## Pack selection and RAM

After enabling pack discovery and the strict ё dictionary, Linux cgroup v2,
0.60 CPU, swap disabled, two simultaneous clients. Startup includes parsing
the loaded grammars. A host timer includes the Docker and HTTP overhead.
Each sample mixes short texts, long synthetic paragraphs and forms queries;
the morphology-only workload requests forms. These are short envelope probes,
not minimum supported limits, isolated CPU benchmarks or sustained load tests.

| Selection | Limit MiB | Peak MiB | End MiB | Responses | Seconds of traffic |
|---|---:|---:|---:|---:|---:|
| ru,en | 160 | 114.03 | 95.79 | 380 | 30 |
| ru,en | 128 | 114.25 | 96.29 | 180 | 15 |
| ru | 96 | 26.45 | 22.87 | 374 | 15 |
| en | 160 | 113.94 | 84.98 | 122 | 15 |
| ru,en morphology only | 48 | 11.29 | 7.54 | 1628 | 15 |

No swap, OOM kills or memory-limit hits in these samples. The two-language
startup now loads English first, then Russian. Prefer 160 MiB or more for
local two-language evaluations, not a hard 114 MiB limit. The much larger
English grammar dominates peak memory. Repeat after adding any new languages:

```sh
python3 -B tests/resources.py --seconds 30
python3 -B tests/resources.py --codes ru --memory 96
python3 -B tests/resources.py --codes en --memory 160
python3 -B tests/resources.py --morphology-only --memory 48
python3 -B tests/resources.py --memory 128
```

## Earlier rule replay

This is an engineering baseline, **not parity**. The inputs are local
resources, not part of the source distribution. Docker Desktop / Linux,
one container per run, 0.60 CPU, 544 MiB RAM, 768 MiB total RAM + swap.

## Repeat the measurement

After building the test and runtime images per README:

```sh
docker build --target replay -t proof-replay .
docker run --rm --network=none --cpus=.6 --memory=544m --memory-swap=768m proof-replay
docker run --rm --network=none --cpus=.6 --memory=544m --memory-swap=768m proof-local:6.8 --coverage
```

Replay measures one engine load per language, then elapsed library calls
(no HTTP, no parallel clients). It reads direct rule examples, excluding
default-off, temp_off and MissingYO. A positive has correction markup or
type=incorrect. A negative must not trigger that rule ID. Rule groups
share IDs; hitting an ID does not prove which subrule fired. Markers are
compared in UTF-16 code units. This is neither a comparison against a live
Java engine nor a measurement on natural text. A lack of a hit does not
automatically imply a bug in a specific rule: interactions matter.

| 6.8 XML | Russian | English |
|---|---:|---:|
| Actual rule elements | 892 | 5545 |
| Off / temp_off | 24 | 198 |
| Parsed for evaluation | 603 | 3642 |
| Rejected with reason | 265 | 1705 |
| Positive examples: same ID | 640 / 1011 | 3893 / 8531 |
| Same ID and exact marker | 637 / 1011 | 3846 / 8531 |
| Negative examples triggering target ID | 7 / 1357 | 190 / 11216 |
| Cold load | 167 ms | 1113 ms |
| Warm p50 / p95 | 0.368 / 1.167 ms | 4.133 / 37.544 ms |

22,115 eligible examples. Measured after the Russian compound work,
before the English sentence-opening and possessive changes. The earlier
run before compound recognition reached the same ID/marker counts but
different timings. Use --coverage for the full per-rule exclusion list.
A rule that parses may still behave differently. In particular:

* RU: suppression directives, skipped-token exceptions, unification,
  sentinel variants, date and other Java filters are incomplete.
* EN: chunk annotations are the largest gap (1090 excluded rules).
  Disambiguation, Java regex constructs, sentinel handling, repetition,
  contraction segmentation and code-only rules remain incomplete.
* Both: only a subset of the native checks and XML rewrites is implemented.
  No general priority or language-specific overlap resolver. Candidate
  ranking uses bounded byte-edit distance in the dictionary encoding,
  not all upstream models. The work limit, 256 distinct misspellings,
  and 5000 XML matches can terminate a check with an error.
* 23 labelled Russian hyphenated spellings (14 acceptable, 9 errors)
  gave 0 false spelling alarms and 0 misses in the native HTTP service.
  Raw Java gave 9 false alarms and 0 misses. This is a regression set,
  not a general quality guarantee or a measure of suggestion accuracy.
  Agreement alone cannot infer sense or select the intended syntactic case.

## Container stress sample

An earlier native HTTP run (before the English opening rule) used two
concurrent clients for 120 s, alternating short artificial RU/EN text with
long repeated paragraphs and varying numeric prefixes. 5100 responses,
p50/p95 12.9/329.76 ms, cgroup memory.peak 127.2 MiB, no swap or OOM.
This includes client and transport overhead. It is not a prolonged soak
or a speed claim: incomplete engines can do substantially less work.
Use fresh containers, the same CPU and memory limits and fixed inputs
when comparing versions. Avoid concurrent builds on the measurement host.
