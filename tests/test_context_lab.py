"""Offline checks for the opt-in lab. No queries to the real corpus or a server."""
import bz2
import hashlib
import io
import unittest
from unittest.mock import patch

import context_lab as lab
import context_controls
import scale_pairs
import fifth
import sixth
import seventh
import word_audit


class Lab(unittest.TestCase):
    def test_samples_keep_both_directions_and_do_not_reuse_an_old_sentence(self):
        lab.verify_distinct((name, lab.pairs(name))
                            for name in (*lab.MIN_PAIRS, "meaning", "casing", "selection",
                                         "lantern", "lantern-typos", "ridge", "ridge-typos"))
        for code, count in (("ru", 15), ("en", 16)):
            case = lab.config(code)
            self.assertEqual(len(case["pairs"]), count)
            self.assertEqual(len(case["probes"]), 16)
            self.assertEqual(len(case["controls"]), 8)
            self.assertEqual(len([r for r in lab.pairs("casing") if r[1] == code]), 8)
            self.assertEqual(len([r for r in lab.pairs("selection") if r[1] == code]), 18)
            self.assertEqual((len(fifth.CLEAN[code]), len(fifth.NAMES[code])), (12, 4))
            self.assertEqual((len(sixth.LITERAL[code]), len(sixth.NAMES[code])), (10, 8))
            self.assertEqual(len([r for r in lab.pairs("lantern") if r[1] == code]), 16)
            self.assertEqual(len([r for r in lab.pairs("lantern-typos") if r[1] == code]), 6)
            self.assertEqual((len(seventh.NAMES[code]), len(seventh.LITERAL[code])), (10, 12))
            self.assertEqual(len([r for r in lab.pairs("ridge") if r[1] == code]), 16)
            self.assertEqual(len([r for r in lab.pairs("ridge-typos") if r[1] == code]), 8)
        self.assertEqual(sum("кот" in pair for pair in lab.config("ru")["pairs"]), 2)

    def test_second_context_draw_excludes_previous_controls_in_both_directions(self):
        raw = "".join(f"{i}\teng\tTest case number {i} has a peach.\n" for i in range(130)).encode()
        prior = list(context_controls.group(raw, {"peach"}, set(), 128))
        rows = list(word_audit.holdout("en", raw, 2))
        self.assertEqual(len(rows), 2)
        for kind, a, original, replacement, d in rows:
            self.assertEqual((kind, original, replacement), ("clean", "peach", "beach"))
            self.assertNotIn((a, original, d), prior)

        def hint(s):
            return [dict(rule=dict(id="LR_EN_WORD_CHOICE", category=dict(id="WORD_CHOICE", name="")),
                         offset=s.index("peach"), length=5, message="", replacements=[dict(value="beach")])]
        rows.append(("injected", "A ", "beach", "peach", "."))
        result = word_audit.evaluate(rows, hint, lambda s: [])
        self.assertEqual((result["clean_added"], result["injected_added"]), (2, 1))
        self.assertEqual(result["candidate_wrong"], 0)

    def test_reciprocal_words_do_not_reenter_in_either_direction(self):
        raw = "".join(f"{i}\teng\tWe debated {word} in room {i}.\n"
                      for i in range(330) for word in ("weather", "whether")).encode()
        def used(rows):
            return {a+w+d for _, a, source, target, d in rows for w in (source, target)}
        before = used(word_audit.holdout("en", raw))
        after = used(word_audit.holdout("en", raw, 4, seventh=True))
        self.assertTrue(before and after and before.isdisjoint(after))

    def test_growth_uses_unique_neighbours_without_changing_the_pilot(self):
        raw = b"1\teng\troom root boot moon soon late date mate\n" * 2
        base = [("boot", "loot")]
        result = scale_pairs.expand("en", raw, base, 4)
        self.assertEqual(result[:1], base)
        self.assertEqual(len({w for pair in result for w in pair}), 8)
        self.assertEqual(scale_pairs.expand("en", raw, base, 3), result[:3])
        with self.assertRaisesRegex(ValueError, "not enough"):
            scale_pairs.expand("en", raw, base, 6)

    def test_context_audit_is_balanced_and_only_counts_exact_slots(self):
        cases = ["Here we see a peach.", "We can pick a peach.", "A peach-colored wall.",
                 "One peach, two peach trees.", "Here is a Peach.", "An empty beach!"]
        sample = "".join(f"{n}\teng\t{s}\n" for n, s in enumerate(cases)).encode()
        group = context_controls.group(sample * 2, {"peach"}, {cases[1].casefold()}, 2)
        self.assertEqual(list(group), [("Here we see a ", "peach", ".")])

        def check(s):
            return [dict(rule=dict(id="LR_EN_WORD_CHOICE", category=dict(id="WORD_CHOICE", name="")),
                         offset=start, length=5, message="", replacements=[dict(value="beach")])
                    for start in (0, s.index("peach"))]

        with patch.object(lab, "cases", return_value=[("", "peach", "beach", "")]):
            stats = context_controls.evaluate("en", sample, check)
        self.assertEqual((stats["original"], stats["original_alerts"]), (2, 2))
        self.assertEqual((stats["injected"], stats["restored"]), (1, 1))

    def test_changed_archive_is_rejected_before_decompression(self):
        data = bz2.compress(b"synthetic")
        spec = ("eng", len(data), hashlib.sha256(data).hexdigest(), 1)
        with patch.dict(lab.FILES, {"en": spec}):
            with patch.object(lab, "urlopen", return_value=io.BytesIO(data)):
                self.assertEqual(lab.verified("en", None), b"synthetic")
            for broken in (b"x" * len(data), data[:-1], data+b"x"):
                with patch.object(lab, "urlopen", return_value=io.BytesIO(broken)):
                    with self.assertRaisesRegex(ValueError, "unverified"):
                        lab.verified("en", None)

    def test_simulation_does_not_hide_grammar_or_count_an_unrelated_alert_as_detection(self):
        def alerts(port, lang, text, ref):
            key = "Lnodon"
            if key not in text:
                return []
            return [dict(rule=dict(id=rule, category=dict(id="", name="")),
                         offset=text.index(key), length=len(key), replacements=[], message="")
                    for rule in ("MORFOLOGIK_RULE_EN_US", "GRAMMAR")]

        with patch.object(lab, "request", alerts):
            stats = lab.baseline(1, False, "en")
        self.assertEqual(stats["casing"], 8)
        self.assertEqual(stats["detected"], 1)
        self.assertEqual(stats["after_skip"], 1)
