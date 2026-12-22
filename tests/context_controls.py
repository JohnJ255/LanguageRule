"""Natural controls and injected substitutions for the opt-in HTTP category.

Reads the existing lab archives. Prints only counts. Not a GEC benchmark:
a substitution can still make sense, and an original may contain mistakes.
"""
import argparse
from collections import Counter, defaultdict
import io
import json
from pathlib import Path
import re

import context_lab as lab
from compare_lt import request, signature
from external import key
from prose import utf16


def group(raw, inventory, excluded, limit):
    # Keep exact lowercase forms, not parts of compounds, once per sentence.
    # Rank by a stable hash before taking the cap, not by service response.
    pattern = re.compile(r"(?<![\w'’-])(?:" + "|".join(map(re.escape, sorted(inventory))) + r")(?![\w'’-])")
    buckets = defaultdict(dict)
    for line in io.BytesIO(raw):
        text = line.decode().rstrip("\r\n").split("\t", 2)[2]
        if not 15 <= len(text) <= 200:
            continue
        match = pattern.search(text)
        if not match or text.casefold() in excluded or pattern.search(text, match.end()):
            continue
        word = match.group()
        buckets[word][key(text.casefold())] = (text[:match.start()], word, text[match.end():])
    for word, rows in sorted(buckets.items()):
        for k in sorted(rows)[:limit]:
            yield rows[k]


def evaluate(lang, raw, check, limit=128):
    dev = list(lab.cases(lang))
    mapping = {b: c for _, b, c, _ in dev}
    if len(mapping) != len(dev):
        raise ValueError("multiple targets require a disambiguation protocol")
    excluded = {s.casefold() for s in lab.CONTROLS[lang]}
    excluded.update((a+w+d).casefold() for a, b, c, d in dev for w in (b, c))
    stats = Counter()
    for kind, changes in (("original", mapping), ("injected", {c: b for b, c in mapping.items()})):
        if len(changes) != len(dev):
            raise ValueError("duplicate target")
        covered = set()
        for a, word, d in group(raw, changes, excluded, limit):
            covered.add(word)
            stats[kind] += 1
            marked = word if kind == "original" else changes[word]
            text = a + marked + d
            for rule, start, size, values, *_ in signature(text, check(text)):
                if not rule.endswith("_WORD_CHOICE") or start*2 != len(utf16(a)) or size*2 != len(utf16(marked)):
                    continue
                stats[kind + "_alerts"] += 1
                if kind == "injected" and values and values[0] == word:
                    stats["restored"] += 1
        stats[kind + "_pairs"] = len(covered)
    return stats


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--download", action="store_true")
    source.add_argument("--archives", type=Path)
    parser.add_argument("--candidate-port", type=int, required=True)
    options = parser.parse_args()
    for code in lab.FILES:
        result = evaluate(code, lab.verified(code, options.archives),
                          lambda s: request(options.candidate_port, code, s, False, word_choice=True))
        print(code, json.dumps(result), flush=True)
