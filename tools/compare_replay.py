"""Compare two replay --audit reports from the same archive, without example text."""
import argparse
from collections import Counter, defaultdict
from pathlib import Path
import re


def read_report(lines):
    rows, totals, clock = {}, {}, {}
    isolated = False
    for line in lines:
        if line.startswith("mode: isolated"):
            isolated = True
        elif line.startswith("case "):
            fields = line.split()
            if len(fields) not in (3, 4):
                raise ValueError("malformed audit row")
            _, key, rule = fields[:3]
            mask = fields[3] if len(fields) == 4 else ""
            if key in rows or not re.fullmatch(r"[a-z]+:\d+", key) or set(mask) - set("CYRMBNFtT"):
                raise ValueError(f"invalid or duplicate row: {key}")
            rows[key] = rule, mask
        elif m := re.match(r"(\w+) calendar=(\S+)", line):
            clock[m[1]] = m[2]
        elif m := re.match(r"(\w+) cold=\S+ n=(\d+) ", line):
            totals[m[1]] = int(m[2])
    counted = Counter()
    for key, (_, mask) in rows.items():
        counted[key.split(":")[0]] += len(mask)
    if not totals or counted != Counter(totals):
        raise ValueError("missing or incomplete --audit report")
    return (isolated, clock), rows


def compare(before, after, *, cases=None, diagnose_isolation=False):
    """Optional cases list receives (row, one-based example, id, from, to)."""
    mode, old = read_report(before)
    other_mode, new = read_report(after)
    # Different modes are meaningful only for a deliberately ordered
    # combined -> isolated diagnosis. This is not a version comparison.
    if diagnose_isolation:
        if mode[0] or not other_mode[0]:
            raise ValueError("expected combined then isolated report")
    elif mode[0] != other_mode[0]:
        raise ValueError("different modes")
    if mode[1] != other_mode[1] or old.keys() != new.keys():
        raise ValueError("different modes, dates or row sets")
    changes = defaultdict(Counter)
    transitions = []
    classes = {c: group for group in ("CYRMB", "FN", "Tt") for c in group}
    for key, (rule, mask) in old.items():
        new_rule, current = new[key]
        if rule != new_rule or len(mask) != len(current):
            raise ValueError(f"rule or example count changed: {key}")
        for example, (a, b) in enumerate(zip(mask, current), 1):
            if classes[a] != classes[b]:
                raise ValueError(f"example type changed: {key}")
            row = changes[key.split(":")[0], rule]
            if a != b:
                row[a + b] += 1
                if cases is not None:
                    transitions.append((key, example, rule, a, b))
    # No partial result if a later row has an incompatible ID or mask.
    if cases is not None:
        cases.extend(transitions)
    return changes


def summary(changes):
    exact = set("CYR")
    return {
        "gained_exact": sum(n for (a, b), n in changes.items() if a not in exact and b in exact),
        "lost_exact": sum(n for (a, b), n in changes.items() if a in exact and b not in exact),
        "gained_correction": sum(n for (a, b), n in changes.items() if b == "C" and a != b),
        "lost_correction": sum(n for (a, b), n in changes.items() if a == "C" and a != b),
        "fixed_false": changes["FN"],
        "new_false": changes["NF"],
        "transitions": dict(sorted(changes.items())),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--details", action="store_true")
    parser.add_argument("--diagnose-isolation", action="store_true",
                        help="compare combined vs isolated XML on the same build, not a version delta")
    parser.add_argument("--cases", action="store_true",
                        help="list changed XML rows and one-based example numbers, without text")
    opts = parser.parse_args()
    cases = [] if opts.cases else None
    with opts.before.open(encoding="utf-8") as before, opts.after.open(encoding="utf-8") as after:
        changes = compare(before, after, cases=cases, diagnose_isolation=opts.diagnose_isolation)
    if opts.diagnose_isolation:
        print("combined -> isolated: gains and losses refer to isolation, not releases")
    for key, example, rule, a, b in cases or ():
        print(f"changed {key} example={example} {rule} {a}->{b}")
    totals = defaultdict(Counter)
    for (lang, rule), counts in sorted(changes.items()):
        if opts.details and counts:
            print(lang, rule, summary(counts))
        totals[lang].update(counts)
    for lang, counts in sorted(totals.items()):
        print(lang, summary(counts))
