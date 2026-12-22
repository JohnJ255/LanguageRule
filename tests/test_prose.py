"""Check bilingual scoring independently of any language data or server."""
from contextlib import redirect_stdout
from io import StringIO
import unittest
from unittest.mock import patch

import prose


class Corpus(unittest.TestCase):
    def test_ranking_loss_cannot_hide_behind_total_repairs_or_the_other_language(self):
        scores = {"ru": {"fixed": 3, "first": 3}, "en": {"fixed": 2, "first": 1}}
        prose.require_repairs(scores, 2, 1)
        with self.assertRaisesRegex(AssertionError, "en.*first choices"):
            prose.require_repairs(scores, 2, 2)
        with self.assertRaisesRegex(AssertionError, "en.*complete repairs"):
            prose.require_repairs(scores, 3, 1)

    def test_deltas_track_changes_of_sentence_even_if_totals_do_not_change(self):
        good = (True, True, True, 0)
        miss = (False, False, False, 1)
        before = {("ru", 2): good, ("ru", 3): miss}
        after = {("ru", 3): good, ("ru", 2): miss}
        self.assertEqual(dict(prose.compare(before, after)["ru"]), dict(
            missed=1, detected=1, lost=1, repaired=1, lost_first=1, gained_first=1,
            new_alerts=1, removed_alerts=1))
        with self.assertRaises(ValueError):
            prose.compare(before, {("ru", 2): good})

    def test_case_corrections_are_valid_but_neither_sentence_can_be_reused(self):
        old = (2, "en", "", "snow", "Snow", " fell.")
        other = (3, "ru", "", "снег", "Снег", " выпал.")
        prose.verify_distinct([("first", [old]), ("next", [other])])
        for duplicate in [
            (4, "en", "Snow ", "fell", "falls", "."),
            (5, "en", "sNow ", "fElll", "fEll", "."),
        ]:
            with self.assertRaisesRegex(ValueError, "first:2 and next:"):
                prose.verify_distinct([("first", [old]), ("next", [duplicate])])

    def test_only_an_intersecting_complete_repair_counts_across_utf16_boundaries(self):
        rows = [
            (2, "en", "🙂 There ", "is", "are", " two mice."),
            (3, "ru", "Ёж ", "спят", "спит", "."),
            (4, "ru", "Кот ", "спят", "спит", "."),
        ]

        def hit(start, length, *values):
            return {"offset": start, "length": length, "rule": {"id": "SAMPLE"},
                    "replacements": [{"value": s} for s in values]}

        def check(_lang, sentence):
            return {
                # The fix covers a wider span; the emoji takes two units.
                "🙂 There is two mice.": [hit(3, 8, "There was", "There are")],
                # An unrelated alert on both versions is not a detection.
                "Ёж спят.": [hit(0, 2, "Еж")],
                "Ёж спит.": [hit(0, 2, "Еж")],
                # The bad range is right, but this replacement is wrong.
                "Кот спят.": [hit(4, 4, "спал")],
            }.get(sentence, [])

        with patch.object(prose, "pairs", return_value=rows), \
                patch.dict(prose.MIN_PAIRS, sample=1), redirect_stdout(StringIO()):
            results = prose.evaluate(check, True, False, "sample")
            self.assertEqual(dict(results["en"]), dict(
                pairs=1, found=1, fixed=1, first=0, other=0, false_sentences=0, false_matches=0))
            self.assertEqual(dict(results["ru"]), dict(
                pairs=2, found=1, fixed=0, first=0, other=1, false_sentences=1, false_matches=1))
            with self.assertRaisesRegex(AssertionError, "unexpected diagnostics"):
                prose.evaluate(check, False, True, "sample")
