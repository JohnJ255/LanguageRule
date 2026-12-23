"""Synthetic, offline controls for the independent corpus probe."""
from io import BytesIO
import json
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import independent_corpus as corpus


def hit(pos, size, *choices):
    return {"rule": {"id": "MORFOLOGIK_TEST", "category": {"id": "", "name": ""}},
            "offset": pos, "length": size, "message": "",
            "replacements": [{"value": c} for c in choices]}


class IndependentCorpus(unittest.TestCase):
    def test_only_wiki_and_verbatim_text_fields_are_selected(self):
        item = "# sent_id = w01000001\n# text = We  re-read it.\n# text_en = Different.\n1\tOther\n"
        news = "# sent_id = n01000001\n# text = News.\n"
        self.assertEqual(corpus.wiki((item + "\n" + news).encode(), 1), {"w01000001": "We  re-read it."})
        for wrong in [item, item + "\n" + item, item + "# text = Duplicate.\n\n" + news,
                      item.replace("text =", "text_ru =") + "\n" + news, news + "\n" + news]:
            with self.assertRaises(ValueError):
                corpus.wiki(wrong.encode(), 1)

    def test_reject_unverified_or_unaligned_inputs_before_scoring(self):
        with patch.object(corpus, "urlopen", return_value=BytesIO(b"unexpected")):
            with self.assertRaisesRegex(ValueError, "unverified"):
                corpus.fetch("ru")
        args = SimpleNamespace(reference_port=8, candidate_port=9, baseline_port=None)
        with patch.object(corpus, "fetch", return_value=b""), \
                patch.object(corpus, "wiki", side_effect=[{"a": ""}, {"b": ""}]):
            with self.assertRaisesRegex(ValueError, "mismatched"):
                corpus.run(args)

    def test_distinct_inputs_preserve_hyphen_and_case(self):
        rows = {"1": "A well-shaped lamp.", "2": "Meet Rowan.", "3": "The plants grew."}
        found = corpus.probes(rows, 1)
        self.assertEqual(found, corpus.probes(dict(reversed(rows.items())), 1))
        self.assertEqual([found[s][0] for s in rows], list(corpus.GROUPS))
        for sid, (_, a, b, changed) in found.items():
            text = rows[sid]
            self.assertEqual(len(changed), len(text) - 1)
            self.assertEqual(changed[:a+1], text[:a+1])
            self.assertEqual(changed[b-2:], text[b-1:])
        self.assertIn("well-", found["1"][3])
        with self.assertRaisesRegex(ValueError, "incomplete"):
            corpus.probes(rows, 2)

    def test_range_overlap_counts_only_the_affected_shape_in_utf16(self):
        text = "🙂 We met Ella-May and Erin."
        # A finding on both groups must not be double counted. A point or
        # a range touching a word boundary is not a positive overlap.
        hits = [hit(10, 1), hit(23, 4), hit(17, 7), hit(21, 2), hit(14, 0)]
        stats = corpus.tally(text, corpus.signature(text, hits))
        self.assertEqual(stats["capital_tokens"], 1)
        self.assertEqual(stats["hyphen_tokens"], 1)
        for name, n in (("hyphen", 1), ("capital", 1), ("mixed", 1), ("other", 2)):
            self.assertEqual(stats[name + "_messages"], n)
            self.assertEqual(stats[name + "_spelling"], n)

    def test_count_shifted_spans_and_first_rank_loss_without_printing_the_text(self):
        text = "🙂 The well-shaped lamp."
        changed = text.replace("shaped", "shped")
        rows = {"id": text}
        probes = {"id": ("hyphen", 6, 17, changed)}

        def checker(value, ref=False):
            if value == changed:
                return [hit(12, 5, "other", "shaped")] if not ref else []
            return [hit(3, 3)] if not ref else []

        def previous(value):
            return [hit(12, 5, "shaped")] if value == changed else [hit(12, 6)]

        result = corpus.evaluate(rows, probes, checker, previous)
        self.assertNotIn("lamp", json.dumps(result))
        self.assertEqual(result["lr"]["hyphen"]["newly_flagged"], 1)
        self.assertEqual(result["baseline"]["hyphen"]["newly_flagged"], 0)
        self.assertEqual(result["lt"]["hyphen"]["any"], 0)
        self.assertEqual(result["lr"]["hyphen"]["any"], 1)
        self.assertEqual(result["changes"], dict(added=1, removed=1, new_rows=0, cleared_rows=0,
                                                  gained_any=0, lost_any=0, gained_first=0, lost_first=1))
