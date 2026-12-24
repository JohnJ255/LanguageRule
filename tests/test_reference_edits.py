"""Offline regression tests on synthetic strings."""
import unittest

from reference_edits import audit, draw, reachable, spans, utf16


class References(unittest.TestCase):
    def test_reserve_both_sides_and_documents_without_padding(self):
        def pair(n):
            return f"We wrot {n} nots today.", f"We wrote {n} notes today."
        a, b, c, d, e = map(pair, range(5))
        pairs = [a, b, c, d, e, (d[0], d[1]+"!")]
        owners = {p[0]: {i} for i, p in enumerate(pairs)}
        owners[b[0]] = owners[a[0]]
        old = [(0, "x", "", *a, "")]
        self.assertEqual(draw(pairs, old, {c[1].casefold()}, owners, 1), [e])
        with self.assertRaises(ValueError):
            draw(pairs, old, {c[1].casefold()}, owners, 2)

    def test_whole_reference_edits_and_utf16_supplementary_prefix(self):
        a, b = "🙂 A fox jumpd here", "🙂 A fox jumped here."
        opts = reachable(a, spans(a, b))
        self.assertEqual(opts, {utf16(b), utf16(b[:-1]), utf16(a+".")})
        hits = [("v", 9, 5, ("jumps", "jumped")), ("p", 19, 0, (".",)),
                ("other", 5, 3, ("wolf",)), ("both", 9, 10, ("jumped here.",))]
        self.assertEqual([e[3] for e in audit(a, b, hits)], [2, 1, 0, 1])
        self.assertFalse(spans(a, a+"."))
        self.assertFalse(spans(a, "A completely different subject."))
