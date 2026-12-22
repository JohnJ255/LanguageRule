# US English — en-US

[Package descriptor](README.md) · [All packs](../Readme_EN.md) · [Local rules](rules/Readme_EN.md)

Use `en-US` for checking text and `en` for morphology. Load only this pack
with `PROOF_LANGUAGES=en` in the normal bilingual image.

The `lt68-en` adapter uses the English grammar from LanguageTool 6.8 and
the `english-pos-dict` 0.6 resources. It also reads lists of multiword
names and case-sensitive spellings. These are imported at build time, not
downloaded when you check a sentence. A dictionary match alone does not
establish that a grammatical construction is correct.

This descriptor and the local XML extensions are original LGPL-2.1-or-later
work. That license does not cover external assets. The upstream English XML
mentions both LGPL terms and GPL material from After the Deadline. No upstream
XML, collection of examples or compiled lexicon is included here.
See the [provenance inventory](../../PROVENANCE.md).
