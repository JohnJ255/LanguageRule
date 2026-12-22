# English XML extensions

[Русский](README.md) · [US English](../Readme_EN.md) · [Pack format](../../Readme_EN.md)

These are original local rules, not a copy of the LanguageTool grammar.
In [usage.xml](usage.xml), `LR_EN_COUNT_NOUN` checks the context of a numeral,
excludes ambiguous readings and asks the dictionary for a plural (`NNS`).

`LR_EN_MOTION_INTO` inspects words outside the marked span. It needs both a
motion verb and evidence of a destination. Movement into a room is different
from entering `in to help`, where `to` starts an infinitive.

Use separate files for extensions and test positive examples, valid
counterexamples and the effect of disabling the new ID. The base grammar
is loaded from a separate resource directory outside Git.
