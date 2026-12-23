"""Fresh eighth split plus two independently written contexts per direction.

Aggregate only: never print corpus sentences. Sources: PROVENANCE.md.
"""
from collections import Counter
import json
from pathlib import Path

from compare_lt import request, signature
import external
import fifth
import natural
from prose import pairs, utf16

# Exactly 929 RU / 774 EN eligible edits across draws five through eight.
# Keep all exclusions (including one edit per document in Russian).
# Do not pad the last draw with duplicates or injected edits.
HUMAN_COUNT = {"ru": 209, "en": 54}


def controls(corpus="summit"):
    groups = {name: {"en": [], "ru": []} for name in ("names", "literal")}
    path = Path(__file__).with_name(corpus + "-controls.tsv")
    for line in path.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            lang, name, text = line.split("\t")
            if not text.strip():
                raise ValueError("empty control")
            groups[name][lang].append(text)
    return tuple(groups.items())


def samples(lang):
    early = set()
    pool = natural.continuation(lang, 2400, reserved=early)
    count = HUMAN_COUNT[lang]
    edits = fifth.next_edits(lang, pool, 720 + count, early)
    human = edits[720:]
    words = list(external.words(lang, external.download(lang), 1920))[1680:]
    reserved = fifth.reserve(edits[:720]) | early
    if len(human) != count or len(words) != 240 or not reserved.isdisjoint(fifth.reserve(human)):
        raise ValueError("invalid eighth split")
    result = {"human": human, "spelling": words}
    for name in ("summit", "summit-typos"):
        result[name] = [(n, "contrast", *row) for n, code, *row in pairs(name) if code == lang]
    return result


def transfer(lang, check, corpus="summit"):
    """Distinguish directional coverage from a single lucky hit on a paraphrase."""
    stats = Counter()
    family = Counter()
    for _, code, a, b, c, d in pairs(corpus):
        if code != lang:
            continue
        source = a + b + d
        hits = signature(source, check(source))
        choices = [options for rule, pos, size, options, *_ in hits
                   if rule.endswith("_WORD_CHOICE") and 2 * pos == len(utf16(a))
                   and 2 * size == len(utf16(b))]
        first = any(options and options[0] == c for options in choices)
        family[b, c] += int(first)
        stats["wrong"] += bool(choices) and not first
        stats["restored"] += first
        stats["total"] += 1
    for count in family.values():
        stats[f"directions_{count}"] += 1
    return stats


def evaluate(lang, options, tasks, corpus="summit"):
    fifth.evaluate(lang, options, tasks, strict_baseline=True, controls=controls(corpus))
    for key, port in (("baseline", options.baseline_port), ("candidate", options.candidate_port)):
        if port is not None:
            stats = transfer(lang, lambda s: request(port, lang, s, False, word_choice=True), corpus)
            print("transfer", lang, corpus, key, json.dumps(stats), flush=True)


def confirm(lang, options):
    # Not part of the first pass: new author, two new contexts per pair.
    rows = [(n, "contrast", *row) for n, code, *row in pairs("snow") if code == lang]
    evaluate(lang, options, {"snow": rows}, "snow")


if __name__ == "__main__":
    args = external.endpoints(__doc__).parse_args()
    for language in ("ru", "en"):
        evaluate(language, args, samples(language))
        confirm(language, args)
