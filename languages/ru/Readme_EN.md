# Russian — ru-RU

[Package descriptor](README.md) · [All packs](../Readme_EN.md) · [Local rules](rules/Readme_EN.md)

Use `ru-RU` for checking text and `ru` for morphology. Load only this pack
with `PROOF_LANGUAGES=ru` in the normal bilingual image.

The `lt68-ru` adapter uses separately imported LanguageTool 6.8 resources.
Local `spelling.txt` adds specific capitalized forms of names. It is not a
general license to substitute `е` for `ё`, and does not create new lemmas.
The default HTTP setting is `yo=optional`. Use `yo=consistent` to request
dictionary-backed suggestions for missing `ё`. Disabling `MissingYO` takes
precedence over this setting.

Original contributions here are LGPL-2.1-or-later. The external Russian
grammar carries Yakov Reztsov's 2008–2023 LGPL-2.1-or-later notice. The
AOT-derived morphology, spelling and frequency resources have separate
provenance. See the [inventory](../../PROVENANCE.md).
