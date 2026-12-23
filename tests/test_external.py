"""Offline checks for selection and scoring; no third-party examples."""
from contextlib import redirect_stdout
from io import StringIO
import json
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import external as ext
import natural
import fifth
import sixth
import seventh
import eighth
import paired_paragraphs


class External(unittest.TestCase):
    def test_latency_probe_checks_stability_and_balances_order(self):
        calls = []
        def check(port, lang, text, ref, strict):
            calls.append((port, strict))
            return []
        with patch.object(paired_paragraphs, "request", check), \
                patch.object(paired_paragraphs, "varied_paragraph", return_value="A test."):
            result = paired_paragraphs.compare("en", 11, 12, 4, True)
            self.assertTrue(result["modes"]["strict"]["identical"])
            self.assertEqual(len(calls), 20)
            for offset in range(4):
                self.assertEqual(len(set(calls[4+offset::4])), 4)
        with patch.object(paired_paragraphs, "request", check), \
                patch.object(paired_paragraphs, "signature", side_effect=[[], [], [], [1]]):
            with self.assertRaisesRegex(ValueError, "different findings"):
                paired_paragraphs.compare("en", 11, 12, 4, True)

    def test_next_split_replays_the_original_pool_and_blanks_early_case_variants(self):
        rows = [(i, "human", f"Line {i}: ", "cat", "kite", ".") for i in range(1500)]
        injected = [(500, "swap", "New ", "bxo", "box", ".")]
        early = {"line 721: kite."}
        with patch.object(natural, "fourth_from", return_value={"injected": injected}) as previous, \
                patch.object(natural, "continuation", return_value=rows), \
                patch.object(ext, "download", return_value=b""), \
                patch.object(ext, "words", return_value=range(1440)):
            prefix = fifth.human("en")
            samples = sixth.samples("en")
            self.assertTrue(fifth.reserve(prefix).isdisjoint(fifth.reserve(samples["human"])))
            self.assertEqual(samples["spelling"], list(range(1200, 1440)))
            self.assertEqual(samples["human"], rows[721:961])
            limited = fifth.next_edits("en", rows, 480, early)
            self.assertEqual(limited, prefix + rows[722:962])
            previous.assert_called_with("en", rows[:1200])

    def test_seventh_split_reserves_the_sixth_words_and_edits(self):
        rows = [(i, "human", f"Row {i} ", "cat", "kite", ".") for i in range(1500)]
        with patch.object(natural, "fourth_from", return_value={"injected": []}), \
                patch.object(natural, "continuation", return_value=rows), \
                patch.object(ext, "download", return_value=b""), \
                patch.object(ext, "words", side_effect=lambda lang, data, limit: range(limit)):
            old, new = sixth.samples("ru"), seventh.samples("ru")
            self.assertTrue(fifth.reserve(old["human"]).isdisjoint(fifth.reserve(new["human"])))
            self.assertEqual(new["human"], rows[960:1200])
            self.assertEqual(new["spelling"], list(range(1440, 1680)))
            latest = eighth.samples("ru")
            self.assertEqual(latest["human"], rows[1200:1409])
            self.assertEqual(latest["spelling"], list(range(1680, 1920)))
            self.assertEqual(eighth.samples("en")["human"], rows[1200:1254])
            with patch.object(natural, "continuation", return_value=rows[:1408]):
                with self.assertRaisesRegex(ValueError, "incomplete disjoint"):
                    eighth.samples("ru")
            with patch.object(natural, "continuation", return_value=rows[:1253]):
                with self.assertRaisesRegex(ValueError, "incomplete disjoint"):
                    eighth.samples("en")

    def test_baseline_receives_strict_only_for_the_new_round_and_swaps_are_counted(self):
        opts = SimpleNamespace(reference_port=1, candidate_port=2, baseline_port=3)
        def check(port, lang, text, reference, word_choice=False):
            self.assertEqual((reference, word_choice), (port == 1, port != 1))
            if text != "A pen." or port == 1:
                return []
            return [dict(rule=dict(id="WORD", category=dict(id="WORD_CHOICE", name="")),
                         offset=port, length=1, message="", replacements=[])]
        output = StringIO()
        with patch.object(fifth, "request", check), patch.object(ext, "request", check), \
                redirect_stdout(output):
            sample = {"check": [(0, "word", "A ", "pan", "pen", ".")]}
            fifth.evaluate("en", opts, sample, strict_baseline=True, controls=())
        result = json.loads(output.getvalue().split(" ", 3)[3])
        self.assertEqual(result["choice_controls"], 1)
        self.assertEqual(result["changes"]["removed_control_spans"], 1)
        self.assertEqual(result["changes"]["added_control_spans"], 1)
        self.assertEqual(result["changes"]["more_control_messages"], 0)

    def test_choice_measurement_separates_new_hints_from_control_alerts(self):
        opts = SimpleNamespace(reference_port=1, candidate_port=2, baseline_port=3)
        rows = {"selection": [(0, "choice", "A ", "pin", "pen", ".")]}
        output = StringIO()

        def response(port, lang, text, reference, word_choice=False):
            self.assertEqual((reference, word_choice), (port == 1, port == 2))
            if port == 3 or (port == 1) == (text == "A pin."):
                return []
            category = "WORD_CHOICE" if word_choice else "TEST"
            return [dict(rule=dict(id="ADVICE", category=dict(id=category, name=category)),
                         offset=2, length=3, message="", replacements=[dict(value="pen")])]

        with patch.object(fifth, "request", response), patch.object(ext, "request", response), \
                redirect_stdout(output):
            fifth.evaluate("en", opts, rows)
        first = json.loads(output.getvalue().splitlines()[0].split(" ", 3)[3])
        self.assertEqual(first["choice_messages"], 1)
        self.assertEqual(first["control_ids"], {"lt": [["ADVICE", 1]], "lr": []})
        self.assertEqual(first["changes"]["gained_first"], 1)

    def test_fifth_reserves_original_edits_and_both_sides_of_previous_injections(self):
        rows = [(i, "human", f"{i}. ", "rain", "snow", ".") for i in range(735)]
        injections = [(480, "swap", "long ", "wasp", "swap", ".")]
        for i, collision in enumerate(("480. SNOW", "480. rain", "long wasp", "long swap", "79. snow")):
            rows[481+i] = (481+i, "human", "", collision, "other", ".")
        with patch.object(natural, "continuation", return_value=rows), \
                patch.object(natural, "fourth_from", return_value={"injected": injections}):
            self.assertEqual(fifth.human("ru"), rows[486:726])
            del rows[725:]
            with self.assertRaisesRegex(ValueError, "incomplete"):
                fifth.human("ru")

    def test_fourth_splits_reserve_both_sides_and_never_inject_into_human_sample(self):
        with patch.object(ext, "words", return_value=range(960)) as words:
            self.assertEqual(ext.sample("en-spelling", {"en": b"x"}, False, fourth=True),
                             list(range(720, 960)))
            words.assert_called_once_with("en", b"x", 960)
        with self.assertRaises(ValueError):
            ext.sample("ru-injected", {}, False, fourth=True)
        rows = [(i, "human", f"{i}. " + "purple window " * 5, "s", "t", ".") for i in range(800)]
        with patch.object(natural, "continuation", return_value=rows):
            result = natural.fourth("en")
        self.assertEqual(result["human"], rows[240:480])
        self.assertEqual(len(result["injected"]), 240)
        self.assertTrue(all(r[0] >= 480 for r in result["injected"]))
        with patch.object(natural, "continuation", return_value=rows[:479]):
            with self.assertRaises(ValueError):
                natural.fourth("en")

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

    def test_third_slice_drops_previous_articles_and_both_spelling_forms(self):
        with patch.object(ext, "words", return_value=range(720)) as words:
            self.assertEqual(ext.sample("ru-spelling", {"ru": b"x"}, False, True), list(range(480, 720)))
            words.assert_called_once_with("ru", b"x", 720)
        with self.assertRaises(ValueError):
            ext.sample("ru-injected", {}, True, True)

        def passages(_, lang, split):
            return [(lang + split, "first" + split), ("unused" + split, "last" + split)]

        def corrupt(lang, rows, exclude=None):
            if exclude is not None:
                self.assertEqual(exclude, {"before", "after"})
                return [doc for doc, _ in rows]
            return [(rows[0][0], "drop", "", "before", "after", "")]

        with patch.object(ext, "passages", passages), patch.object(ext, "corrupt", corrupt):
            result = ext.sample("en-injected", {"flores": b""}, False, True)
            self.assertEqual(result, ["unuseddevtest", "unuseddev"])

    def test_independent_documents_do_not_repeat_sources_or_previous_targets(self):
        pairs = [(f"Here we see {n} bird.", f"Here we see {n} birds.") for n in range(2, 8)]
        owners = {s: {str(i // 2)} for i, (s, _) in enumerate(pairs)}
        owners[pairs[-1][0]].add("ambiguous")
        excluded = {pairs[-2][1].casefold(), pairs[0][0].casefold()}
        selected = list(natural.selected(pairs, 5, excluded, owners))
        self.assertEqual(len(selected), 2)
        self.assertEqual(selected, list(natural.selected(reversed(pairs), 5, excluded, owners)))
        self.assertIn(ext.key(pairs[1][0]), {row[0] for row in selected})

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
        self.assertEqual(report["lr_minus_baseline"]["recall"], 0.5)
        self.assertEqual(report["changes"], dict(gained_first=1, gained_any=1, lost_first=0, lost_any=0,
                                                fewer_control_messages=1, more_control_messages=1,
                                                removed_control_spans=1, added_control_spans=1,
                                                fewer_source_extras=0, more_source_extras=0))

    def test_lost_first_is_not_a_lost_option_and_an_already_alerted_control_can_get_worse(self):
        def hits(*options):
            return [{"rule": {"id": "X", "category": {"id": "", "name": ""}}, "message": "",
                     "offset": 0, "length": 1, "replacements": [{"value": s} for s in options]}]

        result = ext.measure([("doc", "word", "", "x", "y", "")],
                             lambda t, _: hits("z", "y") if t == "x" else hits("x") * 3,
                             lambda t: hits("y"))
        delta = result["changes"]
        self.assertEqual((delta["lost_first"], delta["lost_any"]), (1, 0))
        self.assertEqual((result["newly_alerted_controls"], delta["more_control_messages"]), (0, 2))
        self.assertEqual(delta["more_source_extras"], 1)

    def test_ru_excludes_entire_recognizable_previous_documents_even_if_flagged(self):
        data = ("document_id,status,text,corrected\n"
                "1,,These birds flies.,These birds fly.\n"
                "2,,This boat float.,This boat floats.\n"
                "1,review,OLD text,OLD goal\n").encode()
        with patch.object(natural, "download", return_value=data), \
                patch.object(natural, "rows", return_value=[("Old text", "Old goal")]):
            result = natural.third("ru")
        self.assertEqual([ext.key("This boat float.")], [row[0] for row in result])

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
