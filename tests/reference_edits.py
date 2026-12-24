"""Opt-in local evaluation of real edits with two to four changed spans.

Use only the hash-checked inputs in natural.py. No sentences, suggestions,
document identifiers or annotations leave memory. See PROVENANCE.md.
"""
from collections import Counter, defaultdict
from difflib import SequenceMatcher
import json
import re

from compare_lt import signature, utf16
from external import endpoints, key, local_checks
import natural


def spans(source, target):
    """Character alignment is deterministic, not a linguistic error annotation."""
    matcher = SequenceMatcher(None, source, target, autojunk=False)
    if matcher.ratio() < .80:
        return []
    changes = [(a, b, target[c:d]) for kind, a, b, c, d in matcher.get_opcodes()
               if kind != "equal"]
    if not 2 <= len(changes) <= 4 or any(max(b-a, len(s)) > 10 for a, b, s in changes):
        return []
    return changes


def draw(pairs, old, excluded, owners=None, count=96):
    # Never reuse either side or the source document of a historical
    # selection, even when the adjacent reference would be different.
    seen = set(excluded)
    blocked = set()
    for _, _, prefix, bad, good, suffix in old:
        if owners is not None:
            blocked.update(owners[prefix+bad+suffix])
        seen.update((prefix+x+suffix).casefold() for x in (bad, good))
    refs = defaultdict(set)
    for src, dst in pairs:
        if isinstance(src, str) and isinstance(dst, str):
            refs[src].add(dst)
    chosen = []
    for src in sorted(refs, key=key):
        if len(refs[src]) != 1:
            continue
        dst, = refs[src]
        if not all(12 <= len(t) <= 300 and t == t.strip() and t.casefold() not in seen
                   and not re.search(r"[@<>\[\]{}|\r\n]|\d{5}|https?:|www\.", t, re.I)
                   for t in (src, dst)):
            continue
        if not spans(src, dst):
            continue
        if owners is not None:
            if len(owners[src]) != 1 or not owners[src].isdisjoint(blocked) or not all(owners[src]):
                continue
            blocked.update(owners[src])
        seen.update((src.casefold(), dst.casefold()))
        chosen.append((src, dst))
        if len(chosen) == count:
            return chosen
    raise ValueError("incomplete independent edit set")


def sample(lang):
    pairs = list(natural.rows(lang))
    if lang == "ru":
        pairs, excluded, owners = natural.document_pool(pairs)
        return draw(pairs, natural.selected(pairs, 2400, excluded, owners), excluded, owners)
    return draw(pairs, natural.selected(pairs, 2560), set())


def reachable(src, changes):
    """One suggestion may implement one or several complete reference edits."""
    states = {src}
    for a, b, value in reversed(changes):
        states |= {t[:a]+value+t[b:] for t in states}
    return {utf16(t) for t in states if t != src}


def audit(src, dst, hits):
    allowed = reachable(src, spans(src, dst))
    raw = utf16(src)
    for rule, pos, size, options, *_ in hits:
        rank = next((j for j, s in enumerate(options, 1)
                     if raw[:2*pos]+utf16(s)+raw[2*(pos+size):] in allowed), 0)
        yield rule, pos, size, rank, len(options)


def evaluate(pairs, check, baseline=None, ledger=False):
    counters = defaultdict(Counter)
    for i, (src, dst) in enumerate(pairs, 1):
        for name, call in (("lt", lambda t: check(t, True)),
                           ("lr", lambda t: check(t, False)), ("before", baseline)):
            if call is None:
                continue
            results = list(audit(src, dst, signature(src, call(src))))
            ranks = [a[3] for a in results]
            counters[name].update(rows=1, alerts=len(results), with_alert=bool(results),
                                  first_rows=1 in ranks, any_rows=any(ranks),
                                  first_hits=ranks.count(1), any_hits=sum(bool(r) for r in ranks))
            if ledger:
                for j, row in enumerate(results, 1):
                    print(json.dumps([i, name, j, *row]))
    return counters


if __name__ == "__main__":
    parser = endpoints(__doc__)
    parser.add_argument("--ledger", action="store_true", help="coordinates and ranks only")
    args = parser.parse_args()
    for code in ("ru", "en"):
        callers = local_checks(code, args)
        print(code, flush=True)
        print(json.dumps(evaluate(sample(code), *callers, ledger=args.ledger), sort_keys=True))
