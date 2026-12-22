"""Synthetic unit tests for paired proofreading measurements, no services."""
from collections import Counter
from io import StringIO
import json
import unittest
from unittest.mock import Mock

from compare_edits import cases, evaluate, rates, score, summary


class EditAudit(unittest.TestCase):
    def test_multi_reference_utf16_insertions_and_false_suggestions(self):
        text = "🙂 cat go"
        edits = [(2, 2, ["a ", "the "]), (6, 8, ["goes"])]
        # A full phrase and a direct insertion are two alerts on the
        # same error. Only one can earn credit. A wrong first choice
        # counts against precision even if the next one is ideal.
        hits = [("A", 3, 3, ["the cat"]), ("B", 3, 0, ["a "]),
                ("C", 7, 2, ["went", "goes"]), ("D", 3, 3, [])]
        c = score(text, edits, hits)
        self.assertEqual((c["tp"], c["fp"], c["fn"]), (1, 3, 1))
        self.assertAlmostEqual(rates(c)["f0.5"], 5/18)
        self.assertEqual(score(text, edits, [("X", 7, 2, ["goes"])])["tp"], 1)
        clean = rates(score(text, [], []))
        self.assertIsNone(clean["precision"])
        self.assertIsNone(clean["recall"])
        self.assertIsNone(clean["f0.5"])
        self.assertEqual(clean["control_alert_rate"], 0)

    def test_annotation_and_duplicate_checks_do_not_quote_input(self):
        path = Mock()
        def load(edits):
            path.open.return_value = StringIO(json.dumps(
                dict(lang="ru", doc="d", text="Снег шол.", edits=edits)))
            return list(cases(path))
        for edits in ([[5, 8, ["шол"]]], [[0, 10, ["X"]]], [[5, 8, []]],
                      [[True, 1, ["X"]]], [[1, 3, ["a"]], [2, 4, ["b"]]]):
            with self.assertRaisesRegex(ValueError, "^invalid annotation on line 1$"):
                load(edits)
        valid = load([[5, 8, ["шёл", "шел"]]])
        with self.assertRaisesRegex(ValueError, "^duplicate segment on line 2$"):
            evaluate(valid + valid, lambda *_: [])
        with self.assertRaisesRegex(ValueError, "^invalid or missing service response at segment 1$"):
            evaluate(valid, Mock(side_effect=ValueError("not for output")))
        with self.assertRaisesRegex(ValueError, "empty"):
            evaluate([], lambda *_: [])

    def test_documents_stay_paired_and_undefined_intervals_are_omitted(self):
        c = Counter(tp=1, fp=0, fn=1, controls=0, alerted=0)
        paired = summary([(c, c), (c + c, c + c)], samples=100)
        self.assertEqual(paired["paired_95"]["recall"], [0, 0])
        self.assertNotIn("control_alert_rate", paired["paired_95"])
        errors = [("ru", "one", "Один.", []), ("ru", "one", "Два.", [])]
        report = evaluate(errors, lambda *_: [])["ru"]
        self.assertEqual(report["documents"], 1)
        self.assertEqual(report["lr"]["controls"], 2)
        self.assertEqual(report["paired_95"], {})

    def test_alternating_server_order_does_not_swap_scores(self):
        def check(_lang, _text, reference):
            if reference:
                return []
            return [{"rule": {"id": "X", "category": {"id": "g", "name": "G"}},
                     "offset": 0, "length": 1, "message": "case", "replacements": [{"value": "A"}]}]

        rows = [("en", i, f"a {i}", [(0, 1, ["A"])]) for i in range(4)]
        report = evaluate(rows, check)["en"]
        self.assertEqual(report["lr"]["tp"], 4)
        self.assertEqual(report["lt"]["fn"], 4)
        self.assertEqual(report["paired_95"]["f0.5"], [1, 1])
