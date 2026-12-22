"""Offline checks for selection and scoring; no third-party examples."""
import unittest
from unittest.mock import patch

import external as ext
import natural


class External(unittest.TestCase):
    def test_partial_evaluation_is_explicit_and_does_not_change_sampling(self):
        with patch.object(ext, "download", side_effect=lambda name: name.encode()):
            self.assertEqual(set(ext.inputs(ext.TASKS)), set(ext.SOURCES))
            selected = ext.inputs(["en-injected", "ru-injected"])
            self.assertEqual(selected, {"flores": b"flores"})
            self.assertEqual(ext.inputs(["ru-spelling"]), {"ru": b"ru"})

        def passages(blob, lang, split="devtest"):
            if split == "devtest":
                return [(lang, lang + " old")]
            return [("ru", "new"), ("new", "en old"), ("en", "new"), ("fresh", "other")]

        with patch.object(ext, "passages", passages), patch.object(ext, "corrupt", lambda _, x: x):
            self.assertEqual(ext.sample("en-injected", selected, False), [("en", "en old")])
            self.assertEqual(ext.sample("en-injected", selected, True), [("fresh", "other")])
        with patch.object(ext, "words", return_value=range(480)) as words:
            self.assertEqual(ext.sample("en-spelling", {"en": b"data"}, True), list(range(240, 480)))
            words.assert_called_once_with("en", b"data", 480)

    def test_authentic_edit_selection_preserves_variants_of_small_changes(self):
        for source, target in [
            ("She arrived last week.", "She arrived late last week."),
            ("Please wait here now.", "Please wait here."),
            ("🙂 The kittens sleeps.", "🙂 The kittens sleep."),
        ]:
            left, bad, good, right = natural.compact(source, target)
            self.assertEqual(left + bad + right, source)
            self.assertEqual(left + good + right, target)
        sample = [("Птица прилетел вчера.", "Птица прилетела вчера.")]
        ambiguous = [("The sky look blue.", dst) for dst in ("The sky looks blue.", "The sky looked blue.")]
        rejected = [("There are 45 leaves.", "There are 46 leaves."),
                    ("This is the first long line.", "Write this in another style."),
                    ("Someone@domain.test arrived.", "Someone@domain.test left.")]
        self.assertEqual(list(natural.selected(sample * 2 + ambiguous + rejected)), list(natural.selected(sample)))
        self.assertEqual(len(list(natural.selected(sample))), 1)

    def test_baseline_is_scored_on_same_pairs_without_changing_reference(self):
        rows = [("a", "word", "", "x", "y", ""), ("b", "word", "", "w", "z", "")]

        def hits(text, active):
            if text not in active:
                return []
            return [{"offset": 0, "length": 1, "rule": {"id": "X", "category": {"id": "", "name": ""}},
                     "message": "", "replacements": [{"value": "y"}]}]

        report = ext.measure(rows, lambda t, ref: hits(t, "" if ref else "xz"), lambda t: hits(t, "y"))
        self.assertEqual((report["lt"]["tp"], report["baseline"]["tp"], report["lr"]["tp"]), (0, 0, 1))
        self.assertEqual((report["cleared_controls"], report["newly_alerted_controls"]), (1, 1))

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
