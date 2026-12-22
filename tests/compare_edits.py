"""Local, paired first-suggestion evaluation on fully annotated JSONL.

All offsets in the input are Unicode scalar indices. Use pseudonymous document
IDs to group dependent excerpts. Only aggregate counts leave the scorer.
This is NOT the official ERRANT scorer. A warning without a valid first
replacement counts against precision, including optional style advice.
"""
import argparse
from collections import Counter, defaultdict
import json
import math
import random
import time
from pathlib import Path

from compare_lt import request, signature
from prose import pairs, utf16


def cases(path):
    with path.open(encoding="utf-8") as stream:
        for line, row in enumerate(stream, 1):
            try:
                record = json.loads(row)
                if not isinstance(record, dict) or set(record) != {"doc", "lang", "text", "edits"}:
                    raise ValueError()
                lang, doc, text = record["lang"], record["doc"], record["text"]
                if (lang not in ("ru", "en") or not isinstance(doc, str) or not doc.strip()
                        or not isinstance(text, str) or not text.strip() or len(utf16(text)) > 40000
                        or not isinstance(record["edits"], list)):
                    raise ValueError()
                targets = set()
                end = 0
                for start, stop, variants in record["edits"]:
                    if (type(start) is not int or type(stop) is not int
                            or not end <= start <= stop <= len(text)
                            or not isinstance(variants, list) or not variants
                            or not all(isinstance(v, str) for v in variants)):
                        raise ValueError()
                    outcomes = {text[:start] + v + text[stop:] for v in variants}
                    if text in outcomes or outcomes & targets:
                        raise ValueError()
                    for value in outcomes:
                        utf16(value)
                    targets.update(outcomes)
                    end = stop
                yield lang, doc, text, record["edits"]
            except (TypeError, ValueError):
                raise ValueError(f"invalid annotation on line {line}") from None


def synthetic():
    # The erroneous and corrected versions belong to one cluster.
    for line, code, left, bad, good, right in pairs("sieve"):
        yield code, line, left + bad + right, [(len(left), len(left + bad), [good])]
        yield code, line, left + good + right, []


def score(text, edits, findings):
    # Compare single-edit outcomes, not arbitrary overlaps. An equivalent
    # replacement of a larger phrase and a UTF-16 insertion can both count.
    targets = {utf16(text[:start] + v + text[stop:]): i
               for i, (start, stop, variants) in enumerate(edits) for v in variants}
    used = set()
    source = utf16(text)
    for _, pos, length, options, *_ in findings:
        if options:
            result = source[:2*pos] + utf16(options[0]) + source[2*(pos+length):]
            if result in targets:
                used.add(targets[result])
    return Counter(tp=len(used), fp=len(findings)-len(used), fn=len(edits)-len(used),
                   controls=int(not edits), alerted=int(not edits and bool(findings)),
                   segments=1, errors=len(edits))


def rates(c):
    tp, fp, fn = c["tp"], c["fp"], c["fn"]
    return {
        "precision": tp / (tp + fp) if tp + fp else None,
        "recall": tp / (tp + fn) if tp + fn else None,
        "f0.5": 5*tp / (5*tp + 4*fp + fn) if 5*tp + 4*fp + fn else None,
        "control_alert_rate": c["alerted"] / c["controls"] if c["controls"] else None,
    }


def summary(documents, samples=2000):
    # Paired cluster bootstrap: the same resampled documents for both
    # engines. Do not report an interval for an undefined denominator.
    def aggregate(rows):
        totals = [Counter(), Counter()]
        for row in rows:
            for c, part in zip(totals, row):
                c.update(part)
        return totals

    def differences(totals):
        a, b = map(rates, totals)
        return {k: b[k]-v for k, v in a.items() if v is not None and b[k] is not None}

    totals = aggregate(documents)
    delta = differences(totals)
    values = defaultdict(list)
    rng = random.Random(90210)
    if len(documents) > 1:
        for _ in range(samples):
            sample = rng.choices(documents, k=len(documents))
            for key, value in differences(aggregate(sample)).items():
                values[key].append(value)
    interval = {}
    for key, items in values.items():
        if len(items) == samples:
            items.sort()
            interval[key] = [items[int(.025*samples)], items[int(.975*samples)-1]]
    return {"documents": len(documents),
            "lt": dict(totals[0]) | rates(totals[0]), "lr": dict(totals[1]) | rates(totals[1]),
            "lr_minus_lt": delta, "paired_95": interval}


def evaluate(rows, check, split_sieve=False):
    by_lang = defaultdict(dict)
    seen = set()
    for line, (lang, doc, text, edits) in enumerate(rows, 1):
        if (lang, text) in seen:
            raise ValueError(f"duplicate segment on line {line}")
        seen.add((lang, text))
        group = by_lang[lang].setdefault(doc, (Counter(), Counter()))
        # Alternate order between successive pairs (both versions of
        # each pair see the same order). Keep counters in LT, LR order.
        for ref in ((True, False) if ((line-1)//2) % 2 == 0 else (False, True)):
            counts = group[0 if ref else 1]
            try:
                counts.update(score(text, edits, signature(text, check(lang, text, ref))))
            except Exception:
                raise ValueError(f"invalid or missing service response at segment {line}") from None
    if not by_lang:
        raise ValueError("empty evaluation")
    results = {}
    for lang, groups in by_lang.items():
        documents = list(groups.values())
        results[lang] = summary(documents)
        if split_sieve:
            if len(documents) != 40:
                raise ValueError("unexpected sieve sample size")
            results[lang]["related"] = summary(documents[:12])
            results[lang]["broader"] = summary(documents[12:])
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference-port", type=int, required=True)
    parser.add_argument("--candidate-port", type=int, required=True)
    parser.add_argument("--latency", action="store_true", help="also report client-side latency, no warm-up")
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--sieve", action="store_true", help="bundled synthetic pairs, not independent")
    source.add_argument("--jsonl", type=Path, help="fully annotated, authorized local corpus")
    args = parser.parse_args()
    ports = {args.reference_port, args.candidate_port}
    if len(ports) != 2 or not all(1 <= p <= 65535 for p in ports):
        parser.error("use two distinct loopback ports")

    times = defaultdict(list)

    def check(code, text, ref):
        start = time.monotonic()
        findings = request(args.reference_port if ref else args.candidate_port, code, text, ref)
        if args.latency:
            times[code, "lt" if ref else "lr"].append((time.monotonic()-start)*1000)
        return findings

    result = evaluate(synthetic() if args.sieve else cases(args.jsonl), check, args.sieve)
    for (lang, engine), timings in times.items():
        timings.sort()
        result[lang][engine]["latency_ms"] = {
            "n": len(timings),
            "p50": timings[math.ceil(.50*len(timings))-1],
            "p95": timings[math.ceil(.95*len(timings))-1],
        }
    print(json.dumps({"source": "sieve" if args.sieve else "local", "scores": result},
                     sort_keys=True, allow_nan=False))
