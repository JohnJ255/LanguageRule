"""Offline checks for the opt-in lab. No queries to the real corpus or a server."""
import bz2
from collections import Counter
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
import eighth
import name_controls
import word_audit


class Lab(unittest.TestCase):
    def test_samples_keep_both_directions_and_do_not_reuse_an_old_sentence(self):
        lab.verify_distinct((name, lab.pairs(name))
                            for name in (*lab.MIN_PAIRS, "meaning", "casing", "selection",
                                         "lantern", "lantern-typos", "ridge", "ridge-typos",
                                         "summit", "summit-typos", "snow"))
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

    def test_shape_draw_excludes_both_sides_and_repeated_names(self):
        texts = [
            "Our guide Arville reached the lodge.",
            "Yesterday Arville ran back to the lodge.",
            "Our guide Brindell walked away.",
            "Our guide Marvin carried the ball.",
            "At noon Maxine paid the entire bill.",
            "They bought a long-lasting candle.",
            "He brought a hand-painted bowl.",
        ]
        def sample(lines):
            return name_controls.samples("en", "".join(
                f"{i}\teng\t{t}\n" for i, t in enumerate(lines)).encode(), 2)
        result = sample(texts)
        self.assertEqual(result, sample(reversed(texts)))
        self.assertEqual(set(result["compound"]), set(texts[-2:]))
        self.assertIn(texts[2], result["capital"])
        self.assertEqual(sum(t in result["capital"] for t in texts[:2]), 1)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            sample(texts[:-1])

    def test_shape_audit_selects_only_the_first_eligible_occurrence_in_utf16(self):
        text = "🙂 A Gold-Star sign, ice-blue and ice-blue."
        left = len(lab.utf16(text.split("ice-blue")[0])) // 2
        hits = [("full", left, 8), ("join", left - 2, 6), ("inside", left + 7, 1),
                ("previous", left - 2, 2), ("next", left + 8, 2),
                ("second", left + 13, 8), ("empty", left + 4, 0)]
        self.assertEqual(name_controls.location_counts(text, "compound", hits),
                         {"on_form": 3, "elsewhere": 4})
        with self.assertRaises(ValueError):
            name_controls.location_counts("No compound here.", "compound", [])

    def test_ledger_separates_conflicts_and_preserves_all_alerts_without_text(self):
        text = "🙂 The plum-red kite flew."
        same = ("SPELL", 7, 8, ("plum red", "plum"))
        other = ("SPELL", 7, 8, ("plump red",))
        end = ("STYLE", 21, 4, ())
        responses = {"before": [same, same], "after": [other, end],
                     "lt": [end, (*same[:3], ("plum red",))]}
        entries = list(name_controls.ledger(text, "compound", responses))
        self.assertEqual(entries, list(name_controls.ledger(
            text, "compound", dict(reversed(list(responses.items()))))))
        self.assertEqual(len(entries), 4)
        self.assertEqual(Counter(k for row, _ in entries for k in row["engines"]),
                         Counter({k: len(v) for k, v in responses.items()}))
        self.assertEqual([row["on_form"] for row, _ in entries], [True, True, True, False])
        self.assertEqual(entries[0][0]["engines"], ["before", "lt"])
        self.assertNotIn("plum", repr([row for row, _ in entries]))

    def test_shape_samples_reserve_all_earlier_blocks(self):
        with patch.object(name_controls, "samples", side_effect=lambda l, r, n, **k: {
                "capital": list(range(n)), "compound": list(range(n))}):
            slices = [name_controls.draw("en", b"", i) for i in range(1, 14)]
            for group in ("compound", "capital"):
                self.assertTrue(all(len(d[group]) == 120 for d in slices))
                self.assertEqual([n for d in slices for n in d[group]], list(range(1560)))
            with self.assertRaises(ValueError):
                name_controls.draw("ru", b"", 12)
            with self.assertRaises(ValueError):
                name_controls.draw("en", b"", 14)
            with self.assertRaises(ValueError):
                name_controls.draw("en", b"", 0)
        with patch.object(name_controls, "samples", side_effect=lambda *args, yo_count: {
                "yo": list(range(yo_count))}):
            self.assertEqual(name_controls.draw("ru", b"", 4)["yo"], list(range(120)))
            self.assertEqual(name_controls.draw("ru", b"", 5)["yo"], list(range(120, 240)))
            self.assertEqual(name_controls.draw("ru", b"", 7)["yo"], list(range(360, 480)))
            self.assertEqual(name_controls.draw("ru", b"", 8)["yo"], list(range(480, 600)))
            self.assertEqual(name_controls.draw("ru", b"", 9)["yo"], list(range(600, 720)))
            self.assertEqual(name_controls.draw("ru", b"", 10)["yo"], list(range(720, 840)))
            self.assertEqual(name_controls.draw("ru", b"", 11)["yo"], list(range(840, 960)))

    def test_swap_confines_damage_to_the_selected_component_and_scores_exact_recovery(self):
        for group, word, target in [
            ("capital", "Carl", "Cral"),
            ("compound", "ice-blue", "ice-bule"),
            ("yo", "мёду", "мдёу"),
        ]:
            prefix = "🙂 Я "
            text = prefix + word + " " + word + "."
            mutation = name_controls.transpose(text, group)
            start = len(lab.utf16(prefix)) // 2
            self.assertEqual(mutation, (prefix + target + " " + word + ".",
                                        start, start + len(word)))
            old = [("S", start, len(word), ())]
            good = [("S", start, len(word), ("bad", word))]
            result = name_controls.probe(text, mutation, old, good)
            self.assertEqual(result, dict(probes=1, detected=1, newly_flagged=0, first=0, any=1))
            other = [("S", start, len(word), (word,))]
            result = name_controls.probe(text, mutation, [], other)
            self.assertEqual((result["first"], result["newly_flagged"]), (1, 1))
            self.assertEqual(name_controls.probe(text, mutation, [], [
                ("S", start + len(word) + 1, len(word), (word,))
            ])["detected"], 0)
        self.assertIsNone(name_controls.transpose("A red-hot pan.", "compound"))
        self.assertIsNone(name_controls.transpose("We met Anna today.", "capital"))

    def test_yo_control_is_separate_from_both_ranked_pools(self):
        phrases = ["Стол стоял возле тёмно-синей двери.",
                   "Вчера Борис принёс свёрток в гостиницу.",
                   "В субботу вертолёт привез детали.",
                   "Утром поливочная машина проехала вдоль аллеи."]
        raw = "".join(f"{i}\trus\t{s}\n" for i, s in enumerate(phrases)).encode()
        initial = name_controls.samples("ru", raw, 1)
        extended = name_controls.samples("ru", raw, 1, yo_count=1)
        self.assertEqual(extended.pop("yo"), phrases[2:3])
        self.assertEqual(initial, extended)
        self.assertEqual(name_controls.selected_form("Всё. 🙂 берёза растёт", "yo")[0], "берёза")
        self.assertIsNone(name_controls.selected_form("🙂 ал-берёза, зимовьё2, Ёж", "yo"))
        with self.assertRaisesRegex(ValueError, "incomplete"):
            name_controls.samples("ru", raw, 1, yo_count=2)

    def test_transfer_includes_two_distinct_contexts_for_each_direction(self):
        controls = dict(eighth.controls())
        for lang in ("ru", "en"):
            def directions(name):
                return Counter((b, c) for _, code, _, b, c, _ in lab.pairs(name) if code == lang)
            target = directions("ridge")
            self.assertEqual(len(target), 16)
            self.assertEqual(directions("summit"), target + target)
            self.assertEqual(directions("snow"), target + target)
            self.assertEqual(directions("summit-typos").total(), 10)
            seen = set()
            for group in (fifth.CLEAN, fifth.NAMES, sixth.LITERAL, sixth.NAMES, seventh.LITERAL,
                          seventh.NAMES):
                seen.update(t.casefold() for t in group[lang])
            for name, count in (("names", 12), ("literal", 16)):
                new = {t.casefold() for t in controls[name][lang]}
                self.assertEqual(len(new), count)
                self.assertTrue(new.isdisjoint(seen))
                seen.update(new)
            for name, count in (("names", 12), ("literal", 16)):
                fresh = {t.casefold() for t in dict(eighth.controls("snow"))[name][lang]}
                self.assertEqual(len(fresh), count)
                self.assertTrue(fresh.isdisjoint(seen))
                seen.update(fresh)

    def test_transfer_scores_only_the_intended_category_first_choice_and_position(self):
        rows = [(1, "en", "💡 ", "pan", "pen", "."), (2, "en", "🔔 ", "pan", "pen", "!")]
        def check(s):
            return [dict(rule=dict(id=rule, category=dict(id="WORD_CHOICE", name="")),
                         offset=start, length=3, replacements=[dict(value=v) for v in options], message="")
                    for rule, start, options in [("LR_EN_WORD_CHOICE", 0, ["pen"]), ("XML", 3, ["pen"]),
                                                 ("LR_EN_WORD_CHOICE", 3, ["pen"] if s.endswith(".")
                                                  else ["other", "pen"])]]
        with patch.object(eighth, "pairs", return_value=rows):
            result = eighth.transfer("en", check)
        self.assertEqual(result, {"restored": 1, "wrong": 1, "total": 2, "directions_1": 1})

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
        def extra(s):
            return [dict(hint(s)[0], offset=0, length=1)]
        other = word_audit.evaluate(rows, extra, lambda s: [])
        self.assertEqual(other["candidate_clean_all_choices"], 2)
        self.assertEqual(other["candidate_clean_alerts"], 0)

    def test_reciprocal_words_do_not_reenter_in_either_direction(self):
        raw = "".join(f"{i}\teng\tWe debated {word} in room {i}.\n"
                      for i in range(520) for word in ("weather", "whether")).encode()
        def used(rows):
            return {a+w+d for _, a, source, target, d in rows for w in (source, target)}
        before = used(word_audit.holdout("en", raw))
        after = used(word_audit.holdout("en", raw, seventh=True))
        fresh = used(word_audit.holdout("en", raw, 4, eighth=True))
        self.assertTrue(before and after and before.isdisjoint(after))
        self.assertTrue(fresh and fresh.isdisjoint(before | after))
        with self.assertRaisesRegex(ValueError, "one split"):
            list(word_audit.holdout("en", raw, seventh=True, eighth=True))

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
