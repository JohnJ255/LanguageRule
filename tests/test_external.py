"""Offline checks for selection and scoring; no third-party examples."""
import unittest
from unittest.mock import patch

import external as ext


class External(unittest.TestCase):
    def test_samples_are_reproducible_disjoint_and_single_target(self):
        en = b" samplee->sample\n samplee->samples\n samples->sample\n abcde->fghij,lmnop"
        self.assertEqual(len(list(ext.words("en", en, 1))), 1)
        with self.assertRaises(ValueError):
            list(ext.words("en", en, 2))
        ru = "incorrect,correct\nопечтка,опечатка".encode()
        self.assertEqual(next(ext.words("ru", ru, 1))[3:5], ("опечтка", "опечатка"))
        texts = [("page", f"{i}. " + "little brown rabbits " * 3) for i in range(8)]
        sample = list(ext.corrupt("en", texts, 6))
        self.assertEqual(list(ext.corrupt("en", reversed(texts), 6)), sample)
        self.assertEqual([r[1] for r in sample], ["drop", "swap", "repeat"] * 2)
        for _, _, prefix, bad, good, suffix in sample:
            self.assertNotEqual(bad, good)
            self.assertIn(("page", prefix + good + suffix), texts)

    def test_article_cluster_and_alternate_preserve_utf16(self):
        def check(text, ref):
            if not text.endswith("x"):
                return []
            values = ["y"] if ref else ["z", "y"]
            return [{"rule": {"id": "TEST", "category": {"id": "", "name": ""}},
                     "offset": 2, "length": 1, "message": "",
                     "replacements": [{"value": v} for v in values]}]

        report = ext.measure([("doc", "word", "🙂", "x", "y", ""),
                              ("doc", "word", "😐", "x", "y", "")], check)
        self.assertEqual(report["documents"], 1)
        self.assertEqual(report["lt"]["tp"], 2)
        self.assertEqual(report["lr"]["word_first"], 0)
        self.assertEqual(report["lr"]["any"], 2)
        self.assertEqual(report["lr"]["fp"], 2)
        self.assertEqual(report["lr"]["controls"], 2)
        self.assertEqual(report["paired_95"], {})

    def test_unverified_download_rejected_before_parsing(self):
        with patch.object(ext, "urlopen", return_value=ext.io.BytesIO(b"unverified")):
            with self.assertRaisesRegex(ValueError, "unverified"):
                ext.download("en")
