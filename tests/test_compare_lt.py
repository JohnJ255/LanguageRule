"""Offline tests of differential scoring; neither Java nor language data required."""
from collections import Counter
import unittest

from compare_lt import evaluate_pair, matches, signature


def hit(word, *options, pos=3, length=4, message="hint"):
    return {"offset": pos, "length": length, "message": message,
            "rule": {"id": word, "category": {"id": "A", "name": "Example"}},
            "replacements": [{"value": option} for option in options]}


class Differential(unittest.TestCase):
    def test_same_repair_is_not_the_same_order_range_or_message(self):
        row = (1, "en", "🙂 ", "went", "gone", ".")
        for right, expected in [
            (hit("X", "gone", "go"), (1, 1, 1, 1)),
            (hit("X", "go", "gone"), (1, 0, 0, 0)),
            (hit("Y", "gone", "go"), (0, 0, 0, 1)),
            (hit("X", "gone.", pos=3, length=5), (0, 0, 0, 1)),
            (hit("X", "gone", "go", message="other"), (1, 1, 0, 1)),
        ]:
            def check(lang, text, reference):
                if "gone" in text:
                    return [] if reference else [hit("Z")]
                return [hit("X", "gone", "go") if reference else right]
            c = Counter()
            evaluate_pair(check, row, c)
            self.assertEqual((c["same_id_span"], c["same_replacements"], c["same_all"], c["lr_first"]),
                             expected)
            self.assertEqual((c["lt_fixed"], c["lr_fixed"], c["lr_controls_flagged"]), (1, 1, 1))
        with self.assertRaises(UnicodeError):
            signature("🙂 went.", [hit("X", pos=1, length=0)])

    def test_reject_partial_checks_and_wrong_builds(self):
        data = {"matches": [], "software": {"name": "LanguageTool", "version": "6.8"}}
        self.assertEqual(matches(data, True), [])
        for response in [dict(data, warnings={"incompleteResults": True}),
                         dict(data, software={"name": "LanguageTool", "version": "6.7"})]:
            with self.assertRaises(ValueError):
                matches(response, True)
        with self.assertRaises(ValueError):
            matches(data, False)
