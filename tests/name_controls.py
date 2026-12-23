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
from prose import utf16


PATTERNS = {
    "compound": re.compile(r"(?<![\w'-])[^\W\d_]{3,}-[^\W\d_]{3,}(?![\w'-])"),
    "capital": re.compile(r"(?<=[^\W\d_] )[^\W\d_]{4,}(?![\w'-])"),
}


def selected_form(text, group):
    check = str.islower if group == "compound" else str.istitle
    return next((m for m in PATTERNS[group].finditer(text) if check(m[0])), None)


def location_counts(text, group, hits):
    """Count each message once. A phrase that spans the word touches it;
    an insertion at its edge or a later occurrence of the word does not."""
    match = selected_form(text, group)
    if match is None:
        raise ValueError("missing selection")
    a, b = (len(utf16(text[:p])) // 2 for p in match.span())
    on = sum(length > 0 and pos < b and a < pos + length for _, pos, length, *_ in hits)
    return {"on_form": on, "elsewhere": len(hits) - on}


def samples(lang, raw, count=120):
    # Disallow every word making a text eligible for any old/new
    # word-choice draw, including reciprocal pairs and changed sentences.
    blocked = {s for pair in DIRECTIONS[lang].split() for s in pair.split("=")}
    blocked.update(s for _, b, c, _ in lab.cases(lang) for s in (b, c))
    reserved = {text.casefold() for text in lab.CONTROLS[lang]}
    parts = re.compile(r"[^\W\d_]+")
    pools = {"compound": {}, "capital": {}}
    for line in io.BytesIO(raw):
        text = line.decode().rstrip("\r\n").split("\t", 2)[2]
        if not 25 <= len(text) <= 160 or any(c in text for c in "@<>\t/"):
            continue
        group = "compound"
        match = selected_form(text, group)
        if match is None:
            group = "capital"
            match = selected_form(text, group)
        if match is None:
            continue
        folded = text.casefold()
        if folded in reserved or not blocked.isdisjoint(parts.findall(folded)):
            continue
        rank = key(folded)
        bucket = pools[group]
        name = match[0].casefold()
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
                for location, count in location_counts(text, group, hits).items():
                    counts[engine + "_" + location] += count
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
    parser.add_argument("--next", action="store_true", help="evaluate the next 120 forms per group")
    for name in ("reference", "baseline", "candidate"):
        parser.add_argument("--" + name + "-port", required=True, type=int)
    options = parser.parse_args()
    for code in ("ru", "en"):
        data = samples(code, lab.verified(code, options.archives), 240 if options.next else 120)
        evaluate(code, {group: texts[-120:] for group, texts in data.items()}, options)
