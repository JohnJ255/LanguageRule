"""Opt-in comparison on the Wikipedia subset of Parallel UD 2.19 (test).

See PROVENANCE.md for credits and licence. Use only the original text field;
do not reconstruct prose from tokens, use news items or report corpus text.
An alert on an original is not necessarily a false positive. The additional
one-letter deletions are controlled probes, not human corrections.
"""
from collections import Counter
from hashlib import sha256
import json
import re
from urllib.request import urlopen

from compare_lt import repair, signature
from external import endpoints, key, local_checks
from prose import utf16


SOURCES = {
    "ru": ("Russian", "878b61922328a8cecdec890a4352de981fcae5da", 1922471,
           "777eb1776510d78550cb8a1ce2263ccc5c394c71bfad0cedd76a3be8d5a17350"),
    "en": ("English", "b476442618b0bd52c973bbc0235205397f765f03", 1415384,
           "befc5e901b58732f2308b1aac5cdd804d938362ab31c9fe400c61c28e8e155d8"),
}
WORD = re.compile(r"(?<![\w-])[^\W\d_]+(?:-[^\W\d_]+)*(?![\w-])")
GROUPS = ("hyphen", "capital", "lower")


def fetch(code):
    name, revision, size, digest = SOURCES[code]
    url = (f"https://raw.githubusercontent.com/UniversalDependencies/UD_{name}-PUD/"
           f"{revision}/{code}_pud-ud-test.conllu")
    with urlopen(url, timeout=60) as response:
        data = response.read(size + 1)
    if len(data) != size or sha256(data).hexdigest() != digest:
        raise ValueError("unverified PUD input: " + code)
    return data


def wiki(raw, expected=500):
    rows = {}
    seen = set()
    for block in raw.decode().strip("\n").split("\n\n"):
        ids = re.findall(r"^# sent_id = (.+)$", block, re.M)
        if len(ids) != 1 or not re.fullmatch(r"[nw][0-9]{8}", ids[0]) or ids[0] in seen:
            raise ValueError("invalid PUD identifier")
        sid = ids[0]
        seen.add(sid)
        if sid.startswith("w"):
            terms = re.findall(r"^# text = (.+)$", block, re.M)
            if len(terms) != 1 or not terms[0].strip():
                raise ValueError("invalid PUD text field")
            rows[sid] = terms[0]
    if len(seen) != expected * 2 or len(rows) != expected or len({s.casefold() for s in rows.values()}) != expected:
        raise ValueError("incomplete or duplicate PUD sample")
    return rows


def spans(text):
    """Letter-only shapes, not POS labels. Return half-open Python offsets."""
    for i, word in enumerate(WORD.finditer(text)):
        if "-" in word[0]:
            yield "hyphen", *word.span()
        elif i and word[0].istitle():
            yield "capital", *word.span()
        elif word[0].islower():
            yield "lower", *word.span()


def probes(rows, count=120):
    """At most one deletion per segment, with distinct targets and inputs.

    Reserve one eligible hyphenated form per segment where possible,
    then equal-sized title-case and lowercase contrast samples. Delete
    inside a component, never a hyphen or a component boundary.
    """
    selected, targets = {}, set()
    used = {text.casefold() for text in rows.values()}
    for group in GROUPS:
        n = 0
        for sid in sorted(rows, key=key):
            if sid in selected:
                continue
            text = rows[sid]
            options = []
            for kind, a, b in spans(text):
                word = text[a:b]
                if kind != group or word.casefold() in targets:
                    continue
                for part in re.finditer(r"[^\W\d_]{5,}", word):
                    for j in range(a + part.start() + 1, a + part.end() - 1):
                        changed = text[:j] + text[j+1:]
                        if changed.casefold() not in used:
                            options.append((key(changed), a, b, changed))
            if not options:
                continue
            _, a, b, changed = min(options)
            selected[sid] = group, a, b, changed
            used.add(changed.casefold())
            targets.add(text[a:b].casefold())
            n += 1
            if group != "hyphen" and n == count:
                break
        if not n or (group != "hyphen" and n != count):
            raise ValueError("incomplete PUD probe: " + group)
    return selected


def bounds(text, a, b):
    return len(utf16(text[:a])) // 2, len(utf16(text[:b])) // 2


def touches(hit, interval):
    _, pos, size, *_ = hit
    a, b = interval
    return size > 0 and pos < b and a < pos + size


def tally(text, findings):
    special = [(kind, bounds(text, a, b)) for kind, a, b in spans(text) if kind != "lower"]
    counts = Counter(rows=1, alerted=int(bool(findings)), messages=len(findings))
    counts.update(kind + "_tokens" for kind, _ in special)
    for hit in findings:
        groups = {kind for kind, interval in special if touches(hit, interval)}
        category = "mixed" if len(groups) > 1 else next(iter(groups), "other")
        counts[category + "_messages"] += 1
        if hit[0].startswith("MORFOLOGIK"):
            counts[category + "_spelling"] += 1
    return counts


def evaluate(rows, selected, check, baseline=None):
    callers = {"lt": lambda t: check(t, True), "lr": lambda t: check(t, False)}
    if baseline:
        callers["baseline"] = baseline
    result = {k: {"original": Counter(), **{g: Counter() for g in GROUPS}} for k in callers}
    changes = Counter()
    for sid, original in rows.items():
        alerts = {}
        ranks = {}
        for name, call in callers.items():
            findings = signature(original, call(original))
            alerts[name] = Counter(hit[:3] for hit in findings)
            result[name]["original"].update(tally(original, findings))
            if sid not in selected:
                continue
            group, a, b, changed = selected[sid]
            start, end = bounds(changed, a, b-1)
            errors = signature(changed, call(changed))
            ranks[name] = repair(changed, original, start, end, errors)
            interval = bounds(original, a, b)
            before = any(touches(h, interval) for h in findings)
            after = any(touches(h, (start, end)) for h in errors)
            result[name][group].update(n=1, target_before=before, target_after=after,
                                       newly_flagged=after and not before,
                                       first=ranks[name] == 2, any=ranks[name] > 0)
        if baseline:
            old, new = alerts["baseline"], alerts["lr"]
            changes.update(added=sum((new-old).values()), removed=sum((old-new).values()),
                           new_rows=bool(new) and not old, cleared_rows=bool(old) and not new)
            if ranks:
                before, after = ranks["baseline"], ranks["lr"]
                changes.update(lost_any=before > 0 and after == 0,
                               gained_any=after > 0 and before == 0,
                               lost_first=before == 2 and after < 2,
                               gained_first=after == 2 and before < 2)
    if baseline:
        result["changes"] = changes
    return result


def run(args):
    checks = {lang: local_checks(lang, args) for lang in SOURCES}
    source = {lang: wiki(fetch(lang)) for lang in SOURCES}
    if source["ru"].keys() != source["en"].keys():
        raise ValueError("mismatched parallel PUD identifiers")
    selected = {lang: probes(rows) for lang, rows in source.items()}
    if len(selected["ru"]) != 285 or len(selected["en"]) != 281:
        raise ValueError("unexpected PUD probe counts")
    return {lang: evaluate(source[lang], selected[lang], *checks[lang]) for lang in SOURCES}


if __name__ == "__main__":
    print(json.dumps(run(endpoints(__doc__).parse_args()), sort_keys=True))
