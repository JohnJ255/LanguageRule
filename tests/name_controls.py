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

from compare_lt import repair, request, signature
import context_lab as lab
from external import key
from word_audit import DIRECTIONS
from prose import utf16


PATTERNS = {
    "compound": re.compile(r"(?<![\w'-])[^\W\d_]{3,}-[^\W\d_]{3,}(?![\w'-])"),
    "capital": re.compile(r"(?<=[^\W\d_] )[^\W\d_]{4,}(?![\w'-])"),
    "yo": re.compile(r"(?<![\w'-])(?=[а-яё]{4,}(?![\w'-]))[а-яё]*ё[а-яё]*(?![\w'-])"),
}


def selected_form(text, group):
    check = str.istitle if group == "capital" else str.islower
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


def samples(lang, raw, count=120, *, yo_count=0):
    # Disallow every word making a text eligible for any old/new
    # word-choice draw, including reciprocal pairs and changed sentences.
    blocked = {s for pair in DIRECTIONS[lang].split() for s in pair.split("=")}
    blocked.update(s for _, b, c, _ in lab.cases(lang) for s in (b, c))
    reserved = {text.casefold() for text in lab.CONTROLS[lang]}
    parts = re.compile(r"[^\W\d_]+")
    pools = {"compound": {}, "capital": {}}
    if yo_count:
        if lang != "ru" or yo_count < 0:
            raise ValueError("invalid ё sample")
        pools["yo"] = {}
    for line in io.BytesIO(raw):
        text = line.decode().rstrip("\r\n").split("\t", 2)[2]
        if not 25 <= len(text) <= 160 or any(c in text for c in "@<>\t/"):
            continue
        group = "compound"
        match = selected_form(text, group)
        if match is None:
            group = "capital"
            match = selected_form(text, group)
        # Extra control only: never take a row from either ranked pool,
        # even if it is not selected for the current block.
        if match is None and yo_count and "ё" in text:
            group = "yo"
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
        required = yo_count if group == "yo" else count
        chosen = []
        for _, text in sorted(bucket.values()):
            if text.casefold() not in reserved:
                reserved.add(text.casefold())
                chosen.append(text)
            if len(chosen) == required:
                break
        if len(chosen) != required:
            raise ValueError("incomplete shape sample")
        result[group] = chosen
    return result


BLOCKS = tuple(range(1, 12))
EN_ONLY = (12, 13)


def draw(lang, raw, number=1):
    """Keep older draws reproducible: reserve all earlier forms in rank order."""
    if number not in BLOCKS and not (lang == "en" and number in EN_ONLY):
        raise ValueError("unknown sample")
    complete = samples(lang, raw, 120 * number,
                       yo_count=120 * max(0, number - 3) if lang == "ru" else 0)
    return {group: texts[-120:] for group, texts in complete.items()}


def ledger(text, group, responses):
    """Align identical decisions without ever hiding duplicates.

    Different ranges, IDs or first suggestions require separate judgments.
    The caller can inspect a decision in memory, but only its coordinates
    and rule ID may be included in the summary on stdout.
    """
    seen = {}
    for engine, hits in responses.items():
        copies = Counter()
        for hit in hits:
            rule, pos, length, choices = hit[:4]
            first = choices[:1]
            item = rule, pos, length, tuple(first)
            copies[item] += 1
            seen.setdefault((*item, copies[item]), []).append(engine)
    for item in sorted(seen, key=lambda k: (k[1], k[2], k[0], k[3], k[4])):
        rule, pos, length, first, _ = item
        on_form = location_counts(text, group, [(rule, pos, length)])["on_form"]
        yield {"offset": pos, "length": length, "rule": rule,
               "on_form": bool(on_form), "engines": sorted(seen[item])}, first


def transpose(text, group):
    """One reversible interior swap, never across a boundary or the hyphen."""
    form = selected_form(text, group)
    if form is None:
        raise ValueError("missing selection")
    candidates = []
    for part in re.finditer(r"[^\W\d_]{4,}", form[0]):
        start, end = form.start() + part.start(), form.start() + part.end()
        for pos in range(start + 1, end - 2):
            if text[pos] != text[pos+1]:
                changed = text[:pos] + text[pos+1] + text[pos] + text[pos+2:]
                candidates.append((key(changed), changed))
    if not candidates:
        return None
    # Keep the original span even if the swap changes eligibility (e.g. ё).
    return (min(candidates)[1], len(utf16(text[:form.start()])) // 2,
            len(utf16(text[:form.end()])) // 2)


def probe(text, mutation, original, changed):
    """An alert that was already there does not count as a new detection."""
    edited, start, end = mutation

    def hit(rows):
        return any(size and pos < end and start < pos + size
                   for _, pos, size, *_ in rows)

    rank = repair(edited, text, start, end, changed)
    return dict(probes=1, detected=int(hit(changed)),
                newly_flagged=int(hit(changed) and not hit(original)),
                first=int(rank == 2), any=int(rank > 0))


def evaluate(lang, data, args):
    ports = args.reference_port, args.baseline_port, args.candidate_port
    if len(set(ports)) != 3 or not all(0 < p <= 65535 for p in ports):
        raise ValueError("use distinct loopback ports")
    for group, texts in data.items():
        counts = Counter()
        for i, text in enumerate(texts, 1):
            responses = {}
            previous = Counter()
            mutation = transpose(text, group) if args.swaps else None
            for engine, port in zip(("lt", "before", "after"), ports):
                hits = signature(text, request(port, lang, text, engine == "lt"))
                responses[engine] = hits
                if mutation:
                    edited = mutation[0]
                    changed = signature(edited, request(port, lang, edited, engine == "lt"))
                    for name, value in probe(text, mutation, hits, changed).items():
                        counts[engine + "_swap_" + name] += value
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
            if args.ledger:
                for j, (entry, _) in enumerate(ledger(text, group, responses), 1):
                    row = f"{args.sample}:{lang}:{group}:{i}:{j}"
                    print("review", row, json.dumps(entry, sort_keys=True))
        print("shapes", lang, group, len(texts), json.dumps(counts), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--download", action="store_true")
    source.add_argument("--archives", type=Path)
    split = parser.add_mutually_exclusive_group()
    split.add_argument("--sample", type=int, choices=BLOCKS + EN_ONLY, default=1,
                       help="120 forms per group; 4–11 include a Russian ё control, 12–13 English only")
    split.add_argument("--next", action="store_const", const=2, dest="sample",
                       help="alias for --sample 2")
    parser.add_argument("--ledger", action="store_true",
                        help="include per-alert coordinates and IDs, never text or suggestions")
    parser.add_argument("--swaps", action="store_true",
                        help="measure recovery of interior transpositions separately")
    for name in ("reference", "baseline", "candidate"):
        parser.add_argument("--" + name + "-port", required=True, type=int)
    options = parser.parse_args()
    for code in (("en",) if options.sample in EN_ONLY else ("ru", "en")):
        evaluate(code, draw(code, lab.verified(code, options.archives), options.sample), options)
