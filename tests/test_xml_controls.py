import unittest
from xml.etree import ElementTree

import xml_controls as audit


class XmlControls(unittest.TestCase):
    def test_compare_distinguishes_new_shared_and_removed_alerts(self):
        examples = {"en": [[ElementTree.fromstring(f"<example>{s}</example>")
                            for s in ("one", "two", "three", "four")]]}
        seen = []

        def check(lang, text):
            seen.append(text)
            return [{"rule": {"id": "R" if text == "two" else "OTHER"}}]

        report = audit.compare({("en", 1): ("R", "FFNN")}, {("en", 1): ("R", "NFNF")}, examples, check)
        self.assertEqual(seen, ["one", "two", "four"])
        self.assertEqual(report["en"], dict(F_to_N=1, N_to_F=1, before_only=1, before_shared=1,
                                            after_shared=1, after_only=1))

    def test_rejects_misaligned_or_partial_replays_before_scoring(self):
        with self.assertRaises(ValueError):
            audit.cases(["case en:12 R YY"])
        with self.assertRaises(ValueError):
            audit.compare({("ru", 1): ("R", "F")}, {("ru", 1): ("X", "F")}, {}, None)
        with self.assertRaises(ValueError):
            audit.grammar("ru", b"<rules/>")
