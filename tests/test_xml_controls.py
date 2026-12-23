import unittest
from xml.etree import ElementTree

import xml_controls as audit
import xml_default as live


class XmlControls(unittest.TestCase):
    def test_live_controls_inherit_ids_and_separate_swaps_from_total_alerts(self):
        root = ElementTree.fromstring("""
            <rules><rulegroup id="G"><rule>
              <example>A<marker>B</marker>C</example><example correction="">X</example>
              <example type="triggers_error">Y</example><example>D</example>
            </rule></rulegroup>
            <rule id="X" default="off"><example>not used</example></rule></rules>""")
        rows = list(live.controls(root))
        self.assertEqual(rows, [((1, 0), "G", "ABC"), ((1, 3), "G", "D")])
        def check(target):
            return live.measure(rows, lambda text: [{"rule": {"id": "G" if text == target else "OTHER"}}])
        report = live.compare(check("D"), check("ABC"), check("D"))
        self.assertEqual([report[k] for k in ("same_id_removed", "same_id_new", "alerted_new",
                                             "after_shared", "before_only", "after_messages")],
                         [1, 1, 0, 1, 1, 2])
        with self.assertRaisesRegex(ValueError, "unaligned"):
            live.compare(check("D"), {}, check("ABC"))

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
