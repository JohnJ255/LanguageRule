"""Interleaved latency probe on two warm loopback services; no external data."""
import argparse
import json
import math
import statistics
import time

from compare_lt import request, signature
from resources import varied_paragraph


def compare(code, baseline, candidate, rounds=20, exact=False):
    if baseline == candidate or not all(0 < p <= 65535 for p in (baseline, candidate)):
        raise ValueError("use two different loopback ports")
    if rounds < 4 or rounds % 4:
        raise ValueError("rounds must be a positive multiple of four")
    text = varied_paragraph(code)
    # Each mode occupies each position once per block of four rounds.
    # Interleave services to avoid measuring only consecutive quota stalls.
    modes = [(baseline, False), (candidate, False), (baseline, True), (candidate, True)]
    elapsed = {pair: [] for pair in modes}
    warm = {}
    for run in range(-1, rounds):
        offset = run % len(modes)
        for pair in modes[offset:] + modes[:offset]:
            port, strict = pair
            start = time.perf_counter()
            hits = request(port, code, text, False, strict)
            ms = (time.perf_counter() - start) * 1000
            current = signature(text, hits)
            if run == -1:
                warm[pair] = current
            else:
                if current != warm[pair]:
                    raise ValueError("unstable response on repeated text")
                elapsed[pair].append(ms)
        if exact and any(warm[baseline, mode] != warm[candidate, mode] for mode in (False, True)):
            raise ValueError("different findings on the control paragraph")

    def timing(pair):
        data = sorted(elapsed[pair])
        return [round(statistics.median(data), 2), round(data[math.ceil(.95 * rounds)-1], 2)]

    return {"language": code, "characters": len(text), "rounds": rounds,
            "modes": {label: {"identical": warm[baseline, mode] == warm[candidate, mode],
                              "before_ms": timing((baseline, mode)), "after_ms": timing((candidate, mode))}
                      for label, mode in (("default", False), ("strict", True))}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-port", required=True, type=int)
    parser.add_argument("--candidate-port", required=True, type=int)
    parser.add_argument("--rounds", type=int, default=20)
    parser.add_argument("--exact", action="store_true", help="fail on differences between versions")
    args = parser.parse_args()
    for language in ("ru", "en"):
        print(json.dumps(compare(language, args.baseline_port, args.candidate_port, args.rounds, args.exact)),
              flush=True)
