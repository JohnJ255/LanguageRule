"""Optional Tatoeba shape controls, independent of word-choice draws.

Report alerts, NOT a false-positive rate: originals are not proofread gold.
See PROVENANCE.md for pinned archive terms. Never print the texts.
"""
import argparse
from collections import Counter
import io
import json
from pathlib import Path
import re

from compare_lt import request, signature
import context_lab as lab
from external import key
from word_audit import DIRECTIONS


def samples(lang, raw, count=120):
    # Disallow every word making a text eligible for any old/new
    # word-choice draw, including reciprocal pairs and changed sentences.
    blocked = {s for pair in DIRECTIONS[lang].split() for s in pair.split("=")}
    blocked.update(s for _, b, c, _ in lab.cases(lang) for s in (b, c))
    reserved = {text.casefold() for text in lab.CONTROLS[lang]}
    parts = re.compile(r"[^\W\d_]+")
    compound = re.compile(r"(?<![\w'-])[^\W\d_]{3,}-[^\W\d_]{3,}(?![\w'-])")
    capital = re.compile(r"(?<=[^\W\d_] )[^\W\d_]{4,}(?![\w'-])")
    pools = {"compound": {}, "capital": {}}
    for line in io.BytesIO(raw):
        text = line.decode().rstrip("\r\n").split("\t", 2)[2]
        if not 25 <= len(text) <= 160 or any(c in text for c in "@<>\t/"):
            continue
        word = next((w for w in compound.findall(text) if w.islower()), None)
        group = "compound"
        if word is None:
            group = "capital"
            word = next((w for w in capital.findall(text) if w.istitle()), None)
        if word is None:
            continue
        folded = text.casefold()
        if folded in reserved or not blocked.isdisjoint(parts.findall(folded)):
            continue
        rank = key(folded)
        bucket = pools[group]
        name = word.casefold()
        if name not in bucket or rank < bucket[name][0]:
            bucket[name] = rank, text
    result = {}
    for group, bucket in pools.items():
        chosen = []
        for _, text in sorted(bucket.values()):
            if text.casefold() not in reserved:
                reserved.add(text.casefold())
                chosen.append(text)
            if len(chosen) == count:
                break
        if len(chosen) != count:
            raise ValueError("incomplete shape sample")
        result[group] = chosen
    return result


def evaluate(lang, data, args):
    ports = args.reference_port, args.baseline_port, args.candidate_port
    if len(set(ports)) != 3 or not all(0 < p <= 65535 for p in ports):
        raise ValueError("use distinct loopback ports")
    for group, texts in data.items():
        counts = Counter()
        for text in texts:
            previous = Counter()
            for engine, port in zip(("lt", "before", "after"), ports):
                hits = signature(text, request(port, lang, text, engine == "lt"))
                counts[engine + "_alerted"] += bool(hits)
                counts[engine + "_messages"] += len(hits)
                selected = Counter(row[:3] for row in hits)
                if engine == "before":
                    previous = selected
                if engine == "after":
                    counts["added"] += sum((selected - previous).values())
                    counts["removed"] += sum((previous - selected).values())
        print("shapes", lang, group, len(texts), json.dumps(counts), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--download", action="store_true")
    source.add_argument("--archives", type=Path)
    for name in ("reference", "baseline", "candidate"):
        parser.add_argument("--" + name + "-port", required=True, type=int)
    options = parser.parse_args()
    for code in ("ru", "en"):
        evaluate(code, samples(code, lab.verified(code, options.archives)), options)
