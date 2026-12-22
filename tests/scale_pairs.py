"""Static footprint of the experiment, NOT a list of recommended word pairs.

No text, partners or statistics are retained on disk. Two lexically close
words can be perfectly legitimate; only index growth is measured here.
"""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import io
from itertools import islice
import json
from pathlib import Path
import re

import context_lab


def expand(lang, raw, base, limit):
    if limit < len(base):
        raise ValueError("a smaller inventory would change the pilot")
    if limit == len(base):
        return list(base)
    # Deterministic stress cases: order the vocabulary by a stable hash, NOT
    # by corpus frequency. Counted on a fixed prefix only to bound peak RAM.
    counts = Counter()
    pattern = re.compile(r"[а-яё]{4,12}" if lang == "ru" else r"[a-z]{4,12}")
    for line in islice(io.BytesIO(raw), 100000):
        for word in line.decode().split("\t", 2)[2].split():
            token = word.strip('.,;:!?"()«»')
            if pattern.fullmatch(token):
                counts[token] += 1
    used = {word for row in base for word in row}
    previous = defaultdict(list)
    result = list(base)
    for word in sorted((w for w in counts if counts[w] >= 2 and w not in used),
                       key=lambda w: sha256(w.encode()).digest()):
        for i in range(len(word)):
            key = word[:i] + "_" + word[i+1:]
            for other in previous[key]:
                if other in used:
                    continue
                result.append(tuple(sorted((other, word))))
                used.update((other, word))
                if len(result) == limit:
                    return result
                break
            if word in used:
                break
            previous[key].append(word)
    raise ValueError("not enough lexical neighbours")


def measure(lang, raw, steps=(50, 250, 500)):
    config = context_lab.config(lang)
    base = config["pairs"]
    inventory = expand(lang, raw, base, max(steps))
    for size in (len(base), *steps):
        result = context_lab.run(dict(config, pairs=sorted(inventory[:size])), raw)
        fields = ["pairs", "rows", "index_bytes", "packed", "training_peak_kib"]
        if size == len(base):
            fields += ["calibration", "external", "probes"]
        print(lang, json.dumps({name: result[name] for name in fields}), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--download", action="store_true")
    group.add_argument("--archives", type=Path)
    args = parser.parse_args()
    for code in context_lab.FILES:
        measure(code, context_lab.verified(code, args.archives))
