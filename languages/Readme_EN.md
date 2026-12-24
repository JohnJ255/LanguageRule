# Language packs

[Русский](README.md) · [LanguageRule in English](../Readme_EN.md)

Each language has a directory. Its name is the short code used by `/forms` and
`/analyze`. The manifest supplies the full locale for `/v2/check`. The current
loader supports one locale per short code. Adding or editing a text pack
requires a restart, not a rebuild.

```text
languages/
  ru/
    language.json
    disambiguation.xml
    spelling.txt
    rules/prose.xml
    rules/usage.xml
  en/
    language.json
    disambiguation.xml
    rules/usage.xml
  xx/
    language.json
    lexicon.tsv
    rules/agreement.xml
```

[Russian](ru/Readme_EN.md) and [US English](en/Readme_EN.md) use imported
resources. The example `xx` lives under [tests/packs/xx](../tests/packs/xx),
not alongside the production language descriptors. Its words and tags are
invented for testing.

## Build a pack in three files

**1. Manifest** — `language.json`:

```json
{"locale":"xx-XX","adapter":"text","license":"LGPL-2.1-or-later"}
```

Use a short code of two to eight lowercase ASCII letters. The locale must start
with it. The code `parity` is reserved for a field in the `/coverage` response.
Record the actual license and origin of **your** contributions. A
manifest does not change the terms of external dictionaries.

**2. Lexicon** — `lexicon.tsv` (optional). Each row contains a surface form,
a lemma and a tag, separated by real tabs. Repeat the form on separate lines
for multiple readings.

```text
lumo	lumo	N:SG
lumoi	lumo	N:PL
dai	dai	NUM
```

The part before the first colon groups inflections into families. Rules can
inspect the rest of the tag. This is an in-memory lexicon; it does not guess
paradigms for unknown words. Comments start with `#`.
The `/forms` endpoint preserves dictionary case when the lowercase spelling
does not unambiguously resolve to the same lemma and tag family.

**3. Rule** — `rules/agreement.xml`:

```xml
<rules>
  <category id="GRAMMAR" name="Agreement">
    <rule id="XX_NUMBER">
      <pattern>
        <token>dai</token>
        <marker><token postag="N:SG"/></marker>
      </pattern>
      <message>Plural: <suggestion><match no="2" postag="N:PL"/></suggestion>.</message>
    </rule>
  </category>
</rules>
```

Here `dai` supplies context and `marker` limits the correction to the second
word. The engine asks the dictionary for an `N:PL` form of that token's lemma.
The rule is not tied to `lumo`. Add another singular/plural pair to try it.

## Run and test

From the repository root, build without the LanguageTool archive:

```sh
docker build --build-arg DATA=independent -t proof-independent .
python3 -B tests/service.py --independent
```

Mount the parent directory so you can change the example without rebuilding:

```sh
docker run --rm --read-only -v "$PWD/tests/packs:/packs:ro" \
  -e PROOF_PACKS=/packs -e PROOF_LANGUAGES=xx \
  -e PROOF_BIND=0.0.0.0 -e EXPERIMENTAL_PARTIAL_CHECK=1 \
  -p 127.0.0.1:8010:8010 -p 127.0.0.1:8011:8011 proof-independent
```

In a second terminal:

```sh
curl -s http://127.0.0.1:8010/v2/check --data-urlencode language=xx-XX \
  --data-urlencode 'text=dai lumo.'
```

Expect `lumoi` as the replacement. Checking `dai lumoi.` should give no matches.
To add the example to a normal bilingual image instead, use the mount
`-v "$PWD/tests/packs/xx:/data/languages/xx:ro"`. Reload by restarting the process.

## Optional context analysis

Place `disambiguation.xml` beside `language.json`, **outside** `rules/`.
The full checker loads it at startup. It never changes `/analyze` or `/forms`.
In Rust, use `Lexicon::with_disambiguation` before calling `tokenize`.
For example, if `N` and `V` are possible after a determiner `D`:

```xml
<rules>
  <rule id="XX_AFTER_ARTICLE">
    <pattern><token postag="D"/><marker><token postag="N"/></marker></pattern>
    <disambig action="remove" postag="V"/>
  </rule>
</rules>
```

Rules run in file order, left to right, after native tagging and before
final phrase grouping. `filter` keeps matching POS tags, `remove` excludes them.
The action matches a regular expression against the entire tag. No rule
can remove the last reading. `Token::original_readings()` retains the
dictionary analyses. See the [English](en/disambiguation.xml) and
[Russian](ru/disambiguation.xml) examples.

Patterns cannot cross sentence boundaries. Use a DTD-free file up to 4 MiB,
1–2,048 rules, up to 64 positions per pattern and up to 32 repetitions per
position. Use unique IDs for `rule` and `rulegroup`. Nested rules can omit
their ID. Unsupported actions and filters reject the file. These rules do
not emit findings; `/coverage` counts them separately as `context_rules`.

* Use `token`, `and`, `or`, `exception`, `antipattern` (also shared within a group),
  `min`, `max`, `skip`, `SENT_START` and `SENT_END` to specify context.
  Set `raw_pos="yes"` on the pattern for original readings. Predicates with
  `chunk` or `chunk_re` use preliminary groups. Groups are rebuilt after the pass.
* Mark the target with `marker`. When omitted, `filter` and simple `postag`
  assignment target the first position. Skipped words do not change.
  `add`, `replace` and `remove` accept `wd` with a lemma and POS tag. Other
  operations include `filterall`, feature unification, tag references via
  `match` and `ignore_spelling`, which does not suppress grammar. The two
  supported partial-word dictionary filters for RU/EN use Rust, not Java.
* Use `try_tokenize` for explicit errors when the match budget runs out.
  `Checker::check` also returns an error (HTTP 503), whereas `tokenize`
  falls back to native analysis without XML. To experiment directly, call
  `ContextRules::parse(xml)` and then `apply(&lex, &mut tokens)` once on
  tokenized input. Discard the slice on error. This low-level method does
  not rebuild groups.

This is not full LanguageTool compatibility. The separate [annotation
audit](../tools/audit_context.py) does not install external context rules.
For action examples and constraints see the [engine tests](../src/grammar/disambiguation.rs).

## Limits and extension points

* Without `PROOF_LANGUAGES`, all available packs are loaded. An explicitly
  requested but unknown code or invalid manifest stops startup. Files in
  `rules/*.xml` are read in filename order. A pack needs at least one active
  rule unless running with `--morphology-only`.
* Give rules stable, unique IDs. The loader rejects a clash with an active
  ID in an earlier file and unsupported syntax in a local extension.
* Optional `spelling.txt` allows exact spellings, one per line. It does not
  create lemmas. The `text` adapter checks proposed XML replacements against
  these resources; it does not flag every word missing from a small lexicon
  or borrow Russian or English analysis.
* `lt68-ru` and `lt68-en` are adapters for binary dictionaries and imported
  grammars. Their data is not in Git. You can still add local rules to these
  packs. See `/coverage` for rejected external rules.
* Languages that need different segmentation, case handling or morphology
  may require a new Rust adapter. Successful loading is not proof of coverage.

## Contributing a pack

A private pack can live outside the repository and be loaded via `PROOF_PACKS`.
For a contribution, review the license and origin first. Add tests, document
[provenance](../PROVENANCE.md), and explicitly review any new paths, lexicons
and ID prefixes in the [source check](../tools/release_check.py). Its current
allowlist covers only the reviewed RU, EN and example XX contributions.
See the [release procedure](../docs/release.md) (Russian).
