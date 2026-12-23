# LanguageRule

[Русский](README.md) · English

A local Rust proofreading library and HTTP service for Russian and US English.
Use the built-in language adapters or write a pack with your own lexicon and
XML rules. Checks run on the CPU. Neither the build nor the service requires
Java. Text stays on the machine running the service.

**Experimental.** This independent project is not an official LanguageTool
port or a drop-in replacement. In particular, `/v2/check` reports `parity: false`.
Show suggestions for review rather than applying them automatically.

* **Your own data:** the text adapter accepts a TSV lexicon and XML rules.
  Use the `independent` image to develop and test without downloading
  LanguageTool resources.
* **Russian and US English:** the normal build imports selected resources
  from LanguageTool 6.8. The algorithms are implemented in Rust, and the
  external data is not part of this repository.

[Language packs](languages/Readme_EN.md) · [Russian](languages/ru/Readme_EN.md) ·
[US English](languages/en/Readme_EN.md) · [Source and data licenses](PROVENANCE.md)

Further reading in Russian: [HTTP contract](docs/http.md) ·
[Contributing](CONTRIBUTING.md) · [Coverage](docs/coverage.md) ·
[Source checks](docs/release.md).

## Use the library without a server

Add a local path dependency to your Cargo manifest:
`languagerule = { path = "../LanguageRule" }`. This complete example
does not need a database, files or language downloads:

```rust
use languagerule::Checker;

fn main() -> std::io::Result<()> {
    let checker = Checker::from_text(
        "lumo\tlumo\tN:SG\nlumoi\tlumo\tN:PL\n",
        r#"<rules><category id="GRAMMAR" name="Agreement">
          <rule id="XX_NUMBER">
            <pattern><token>dai</token><marker><token postag="N:SG"/></marker></pattern>
            <message>Plural: <suggestion><match no="2" postag="N:PL"/></suggestion>.</message>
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

Use `Packs::load` instead of `from_text` to load a directory of language packs,
including the lexicon, native adapter checks and `rules/*.xml` extensions.
`Lexicon::analyze` returns possible readings of a single word. `tokenize`
provides contextual readings and chunks. `Token::original_readings()` gives
the readings before disambiguation. Token indices are byte offsets, while
public findings use UTF-16 code units.

## Run locally

Run the following commands in Bash from the repository root on Linux or WSL.
You need Docker with BuildKit. The first build needs network access for
base images and the dependencies pinned by `Cargo.lock`. Choose **one** build:

```sh
# Library, service and tiny xx-XX pack only. No LanguageTool archive.
docker build --build-arg DATA=independent -t proof-independent .

# Or ru-RU and en-US, with a SHA-256 verified import.
docker build -t proof-local:6.8 .
```

For RU/EN the [importer](tools/import_resources.py) downloads the standalone
6.8 ZIP from [Maven Central](https://repo.maven.apache.org/maven2/org/languagetool/languagetool-standalone/6.8/)
and checks its SHA-256 before reading it. Dictionaries, XML rules, lists,
messages and notices are extracted as data, including from nested JARs.
[An inventory check](tools/check_resources.py) verifies the 65 selected files
before adding local packs. No Java classes are run. If you have an old
external data directory, import into a fresh one: English multiword names
require three additional resources. Once built, the service runs offline.

Start the bilingual image (or substitute `proof-independent` for the demo):

```sh
docker run --rm --read-only --cpus=.6 --memory=544m --memory-swap=768m \
  -e PROOF_BIND=0.0.0.0 -e EXPERIMENTAL_PARTIAL_CHECK=1 \
  -p 127.0.0.1:8010:8010 -p 127.0.0.1:8011:8011 proof-local:6.8
```

These are reproducible test limits, not minimum requirements. Add
`-e PROOF_LANGUAGES=ru` before the image name to load Russian alone.
For just the lexicon, append `--morphology-only` **after** the image name.
That mode skips grammar compilation and does not start port 8010.

In another terminal:

```sh
curl -sG http://127.0.0.1:8011/forms --data-urlencode language=en --data-urlencode word=children
curl -s http://127.0.0.1:8010/v2/check --data-urlencode language=ru-RU \
  --data-urlencode 'text=Вот красно-желтая ткань.' --data-urlencode yo=consistent
curl -s http://127.0.0.1:8010/v2/check --data-urlencode language=en-US \
  --data-urlencode "text=They didn't went there."
curl -s http://127.0.0.1:8010/v2/check --data-urlencode language=ru-RU \
  --data-urlencode 'personalWords=Лунолесье,светокрыл' --data-urlencode 'text=Вот и Лунолесье.'
```

For the demo pack use `language=xx-XX` and `text=dai lumo.`.
A list of `personalWords` applies only to that request. It is not written
to disk and does not change the morphology endpoints.

**Do not expose the ports to the internet.** The service provides neither
authentication nor TLS. Use trusted administrator-supplied packs and listen
on loopback. Dictionary words sent in URLs may appear in client or proxy logs.
See [security guidance](SECURITY.md) (Russian).

## HTTP at a glance

| Port | Request | Purpose |
|---|---|---|
| 8010 | `GET /v2/languages` | Installed codes and locales |
| 8010 | `GET /coverage` | XML load statistics and exclusions, not accuracy |
| 8010 | `POST /v2/check` | Check text, enabled by `EXPERIMENTAL_PARTIAL_CHECK=1` |
| 8011 | `GET /analyze?language=en&word=drank` | Possible lemma and part-of-speech readings |
| 8011 | `GET /forms?language=en&word=children` | Inflections for a confirmed lemma |

Use UTF-8 form data in the POST body, not in the URL. Provide `language`
(full locale) and `text`, up to 20,000 UTF-16 units in a body up to 256 KiB.
Optional fields: `disabledRules` and `personalWords` (comma-separated,
no spaces), `enabledOnly=false`, and for Russian `yo=optional` or
`yo=consistent`. Disabling `MissingYO` takes precedence. Use short codes
for the two lexicon endpoints.

HTTP now defaults to `level=default`. It excludes optional XML rows tagged
`picky` before overlap resolution. Use `level=picky` for the previous full
profile. Both respect disabled rules. The Rust library's `Checker::check`
and `check_with_yo` retain the full profile for compatibility. Use
`check_with_options` with `CheckLevel::Default` to match ordinary HTTP.

Russian and English accept an independent `wordChoice=off` (default) or
`wordChoice=strict` option. In Rust, use `Checker::check_with_word_choice`
with `WordChoice::Strict`. The additional category `WORD_CHOICE` contains
tentative suggestions, not automatic corrections. For example, “a slice
of breed” can suggest “bread”. Use `disabledRules=LR_EN_WORD_CHOICE` or
`LR_RU_WORD_CHOICE` to suppress these hints. Ordinary XML checks keep
their own IDs and take precedence. Capitalization alone does not make an
unknown word a name. Evidence from repeated mentions stays within the request.

A match includes `offset` and `length` in UTF-16, `message`, `rule.id`,
`rule.category` and `replacements` with a `value` per suggestion. In JavaScript,
use `text.slice(offset, offset + length)` on the original text. Suggestions
may be empty. Never treat an HTTP error as a successful check or apply
results to a document that has changed.

## How checking works

1. Segmentation preserves positions through apostrophes, initials, some
   abbreviations and decimal numbers.
2. Lexical analysis, contextual disambiguation and heuristic chunking
   supply possible grammatical readings.
3. XML patterns use context, exceptions, feature agreement and inflection
   for suggestions. Filters are Rust implementations, not executable plug-ins.
4. Native checks cover spelling, repetition, spacing, capitalization, paired
   punctuation, English articles and other constructions. Russian handling
   includes `ё` and compounds such as `красно-жёлтый` and `человеку-вампиру`.
5. The resolver selects non-overlapping findings, compares equivalent edits
   even when the marked spans differ, removes duplicate suggestions and
   converts offsets to UTF-16.

## Verify a build

Core tests, executable documentation and the demo HTTP contract do not
require the 6.8 archive:

```sh
docker build --target core-test -t proof-core-test .
docker build --build-arg DATA=independent -t proof-independent .
python3 -B tests/service.py --independent
```

For the full bilingual test suite:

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

Each pair is tested twice: with the annotated error and with the corrected
sentence. A successful suggestion has to restore the entire target sentence.
Diagnostics on the corrected version count separately. The sentences are
synthetic regression and transfer tests, not a measure of accuracy on
arbitrary prose. The first eleven regression sets yielded 592 full repairs out of
592, with four diagnostics on the corrected texts. On `sieve`, now also a
regression set, the checker restored 80 of 80 sentences, 79 with the first suggestion,
with no diagnostics on the corrected texts. On `contrast` it restored all
24 sentences, 23 with the first suggestion, with no alerts on controls.
On `scope` it restored all 32 sentences (31 first choices), with one
remaining control alert. On the unseen `frames` set both versions restored
17 of 32 sentences, with six controls still flagged. Neither version fixed
the eight real-word confusions. These synthetic results do not establish parity.
The [fifth evaluation](docs/word-choice.md) covers 960 new external pairs,
repeated names and 36 new real-word confusions. The default mode repaired
2 of those 36 confusions, strict hints 6. This is limited coverage, not
general semantic understanding. The 80 directed rules are original local
cues. The [sixth evaluation](docs/precision-six.md) adds grammatical
constraints for 29 directions and refines name and compound spelling.
With strict hints, a suggestion restored 10 of 32 new real-word errors,
up from 6. Neither version suggested changing the selected word in
3,295 unchanged sentences. Alerts on 240 new corrected English excerpts
fell from 507 to 498 (LT 6.8: 445). This does not establish parity.
Uninflected Russian names remain a source of false positives.
The [seventh evaluation](docs/precision-seven.md) checked 367 disputed XML
examples against local LT 6.8: both engines fired the same ID on 68 of
them. We eliminated 17 of the remaining 299 without losing any positive
XML hits. On new synthetic pairs, strict hints helped restore 10 of 32
real-word errors instead of 8; all 16 typos were restored. Alerts in new
paragraphs with names dropped from 8 to 5 in English and stayed at 18
in Russian. On 960 new external pairs, scores were unchanged.
The separate [statistical index](docs/word-pairs.md) is not shipped
or required by CI.
The default packs use 17 original Russian and 18 English context rules.
The separate audit of external XML does not install
those rules. See the [context rule format](languages/Readme_EN.md),
[fourth external evaluation and error analysis](docs/frames.md),
[third external evaluation and remaining limitations](docs/context-quality.md),
[previous external samples, human edits and control alerts](docs/precision.md),
[first external spelling and text restoration results](docs/external.md) and
[methodology](docs/quality-method.md) (Russian), and
[benchmarks](BENCHMARKS.md) for historical measurements.

You can compare two already running local servers on synthetic pairs:

```sh
python3 -B tests/compare_lt.py --reference-port 8081 --candidate-port 8010 --corpus all
python3 -B tests/compare_edits.py --reference-port 8081 --candidate-port 8010 --sieve --latency
```

This optional diagnostic expects a local LanguageTool 6.8 reference on
the first port and LanguageRule on the second. It never downloads or starts
either server. It compares whole-sentence repairs separately from ordered
rule IDs, UTF-16 ranges, suggestions and messages. The reference server is
not a dependency of the library, Docker build or CI. The second command
counts only correct first choices and penalizes every other warning.
It reports paired intervals by language and separates familiar constructions
from the broader sample. Neither is a representative human evaluation.

## License

Original LanguageRule code, documentation, local rules and synthetic tests
are licensed under [GNU LGPL 2.1 or later](LICENSE), without warranty.
This does **not** relicense imported data. A locally built bilingual image
contains resources not included in the source distribution. Review the
[license and provenance inventory](PROVENANCE.md) before redistributing
an image or language assets.
