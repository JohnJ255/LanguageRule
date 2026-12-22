"""Regression checks for audit comparisons; no grammar archive required."""
from collections import Counter
import unittest

from compare_replay import compare, summary


class Audit(unittest.TestCase):
    def test_isolation_requires_explicit_direction_and_matching_clock(self):
        normal = ["case ru:1 X MCF", "ru calendar=2026-12-01", "ru cold=1s n=3 p50=1us"]
        separate = ["mode: isolated XML rows with native checks", "case ru:1 X CBN", *normal[1:]]
        changes = compare(normal, separate, diagnose_isolation=True)
        self.assertEqual(changes["ru", "X"], Counter(MC=1, CB=1, FN=1))
        for a, b in [(normal, normal), (separate, normal), (separate, separate),
                     (normal, [*separate, "ru calendar=2026-12-02"])]:
            with self.assertRaises(ValueError):
                compare(a, b, diagnose_isolation=True)

    def test_shared_id_keeps_positions_and_separates_span_from_repair(self):
        totals = ["en cold=1s n=7 p50=1us", "ru cold=2s n=1 p50=2us"]
        old = ["case en:12 SAME CNt", "case en:13 SAME RBFC", "case ru:2 SAME F", *totals]
        new = ["case en:13 SAME CCNM", "case en:12 SAME RFT", "case ru:2 SAME N", *totals]
        cases = []
        counts = compare(old, new, cases=cases)
        self.assertEqual(cases[0], ("en:12", 1, "SAME", "C", "R"))
        self.assertIn(("en:13", 4, "SAME", "C", "M"), cases)
        self.assertEqual(len(cases), 8)
        self.assertEqual(counts["ru", "SAME"], Counter(FN=1))
        self.assertEqual(summary(counts["en", "SAME"]), {
            "gained_exact": 1, "lost_exact": 1,
            "gained_correction": 2, "lost_correction": 2,
            "fixed_false": 1, "new_false": 1,
            "transitions": dict(CR=1, NF=1, tT=1, RC=1, BC=1, FN=1, CM=1),
        })
        self.assertFalse(any(compare(old, old).values()))

    def test_incompatible_reports_leave_no_partial_diagnostics(self):
        old = ["case ru:1 X C", "case ru:2 Y N", "ru cold=1s n=2 p50=5us"]
        new = ["case ru:1 X B", "case ru:2 Y F", old[-1]]
        for invalid in [
            new[:-1], new[1:], new + new[:1],
            ["mode: isolated XML rows with native checks", *new],
            ["ru calendar=2014-01-01", *new],
            [new[0], "case ru:2 Y M", new[2]],
            [new[0], "case ru:2 Z F", new[2]],
        ]:
            cases = []
            with self.assertRaises(ValueError):
                compare(old, invalid, cases=cases)
            self.assertEqual(cases, [])
