"""Score original minimal pairs against the local HTTP service, including every ID."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import time
from urllib.parse import urlencode
from urllib.request import build_opener, ProxyHandler

from service import docker

MIN_PAIRS = {"prose": 32, "validation": 24, "transfer": 20, "holdout": 30,
             "generalization": 32, "preview": 24, "acceptance": 16, "field": 24,
             "frontier": 30, "bridge": 32, "crossing": 32, "sieve": 40, "contrast": 12,
             "scope": 16, "frames": 16}


def pairs(corpus):
    for n, line in enumerate(Path(__file__).with_name(corpus + ".tsv").read_text(encoding="utf-8").splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        match = re.fullmatch(r"(ru|en)\t([^\[\]]*)\[([^|\]]+)\|([^|\]]+)\]([^\[\]]*)", line)
        if not match:
            raise ValueError(f"invalid pair on line {n}")
        code, prefix, bad, good, suffix = match.groups()
        if bad == good:
            raise ValueError(f"identical strings on line {n}")
        yield n, code, prefix, bad, good, suffix


def verify_distinct(corpora):
    """A control example must not repeat either version of an earlier sentence."""
    seen = {}
    for corpus, rows in corpora:
        for line, code, prefix, bad, good, suffix in rows:
            # Two versions of a capitalization test may legitimately differ
            # only by case. Collapse those within a pair, never across pairs.
            for value in {(prefix + part + suffix).casefold() for part in (bad, good)}:
                key = (code, value)
                if key in seen:
                    raise ValueError(f"duplicate sentence: {seen[key]} and {corpus}:{line}")
                seen[key] = f"{corpus}:{line}"


def utf16(s):
    return s.encode("utf-16-le")


def evaluate(check, details, require_clean, corpus, outcomes=None):
    scores = {"ru": Counter(), "en": Counter()}
    for line, lang, prefix, error, correct, suffix in pairs(corpus):
        bad = prefix + error + suffix
        good = prefix + correct + suffix
        source = utf16(bad)
        start, end = len(utf16(prefix)), len(utf16(prefix + error))
        matches = check(lang, bad)
        clean = check(lang, good)
        if require_clean and clean:
            raise AssertionError((lang, line, "unexpected diagnostics on the corrected sentence",
                                  [m["rule"]["id"] for m in clean]))
        found, fixed, first, other = False, False, False, 0
        last = 0
        for m in matches:
            a = m["offset"] * 2
            b = a + m["length"] * 2
            assert last <= a < b <= len(source), (line, m)
            source[a:b].decode("utf-16-le")
            last = b
            if a >= end or b <= start:
                other += 1
                continue
            found = True
            for index, value in enumerate(m["replacements"]):
                if source[:a] + utf16(value["value"]) + source[b:] == utf16(good):
                    fixed = True
                    first |= index == 0
        scores[lang].update(pairs=1, found=int(found), fixed=int(fixed), first=int(first),
                            other=other, false_sentences=int(bool(clean)), false_matches=len(clean))
        if outcomes is not None:
            outcomes[lang, line] = (found, fixed, first, len(clean))
        if details:
            def ids(hits):
                return ",".join(m["rule"]["id"] for m in hits) or "-"
            print(lang, line, "first" if first else "fixed" if fixed else "hit" if found else "miss",
                  ids(matches), "clean:", ids(clean))
    for code, score in scores.items():
        assert score["pairs"] >= MIN_PAIRS[corpus], (code, "incomplete corpus")
        print(code, json.dumps(score, sort_keys=True))
    return scores


def compare(before, after):
    """Count losses even when new gains keep aggregate rates unchanged."""
    if not before or before.keys() != after.keys():
        raise ValueError("different sets of examples")
    changes = {code: Counter() for code, _ in before}
    for key, (found, fixed, first, alerts) in before.items():
        now_found, now_fixed, now_first, now_alerts = after[key]
        changes[key[0]].update(
            missed=found and not now_found, detected=now_found and not found,
            lost=fixed and not now_fixed, repaired=now_fixed and not fixed,
            lost_first=first and not now_first, gained_first=now_first and not first,
            new_alerts=max(0, now_alerts - alerts), removed_alerts=max(0, alerts - now_alerts))
    return changes


def require_repairs(scores, min_fixes, min_first):
    for code, score in scores.items():
        if score["fixed"] < min_fixes:
            raise AssertionError((code, "not enough complete repairs", score["fixed"]))
        if score["first"] < min_first:
            raise AssertionError((code, "not enough first choices", score["first"]))


def score(image, options, baseline):
    cid = docker("run", "--rm", "--read-only", "-d", "--pull=never", "--cpus=.6",
                 "--memory=544m", "--memory-swap=768m", "-p", "127.0.0.1::8010",
                 "-e", "PROOF_BIND=0.0.0.0", "-e", "EXPERIMENTAL_PARTIAL_CHECK=1",
                 "--entrypoint", "languagerule", image)
    try:
        api = "http://" + docker("port", cid, "8010") + "/v2/"
        op = build_opener(ProxyHandler({})).open
        deadline = time.monotonic() + 45
        while True:
            try:
                with op(api + "languages", timeout=10) as response:
                    assert {lang["code"] for lang in json.load(response)} == {"en", "ru"}
                break
            except OSError:
                if time.monotonic() >= deadline:
                    raise
                time.sleep(.1)

        def check(code, sentence):
            locale = {"ru": "ru-RU", "en": "en-US"}[code]
            fields = dict(language=locale, text=sentence)
            if options.word_choice and not baseline:
                fields["wordChoice"] = "strict"
            with op(api + "check", urlencode(fields).encode(), timeout=15) as r:
                return json.load(r)["matches"]

        outcomes = {}
        scores = evaluate(check, options.details, options.require_clean and not baseline,
                          options.corpus, outcomes)
        if not baseline:
            require_repairs(scores, options.min_fixes, options.min_first)
            alerts = sum(s["false_matches"] for s in scores.values())
            if options.max_alerts is not None and alerts > options.max_alerts:
                raise AssertionError(("too many diagnostics on clean text", alerts))
        return outcomes
    finally:
        docker("stop", "-t", "2", cid)


def main(options):
    verify_distinct((name, pairs(name)) for name in MIN_PAIRS)
    if options.compare_image:
        print("baseline", options.compare_image)
        before = score(options.compare_image, options, True)
    print("candidate", options.image)
    after = score(options.image, options, False)
    if options.compare_image:
        for code, delta in sorted(compare(before, after).items()):
            print("delta", code, json.dumps(delta, sort_keys=True))
            if options.no_regressions and any(delta[k] for k in
                                              ("missed", "lost", "lost_first", "new_alerts")):
                raise AssertionError((code, "regression against baseline", delta))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--details", action="store_true")
    parser.add_argument("--word-choice", action="store_true", help="strict hints on the candidate only")
    parser.add_argument("--corpus", choices=tuple(MIN_PAIRS), default="prose")
    parser.add_argument("--image", default="proof-local:6.8", help="trusted local build only")
    parser.add_argument("--require-clean", action="store_true")
    parser.add_argument("--min-fixes", type=int, default=0, help="minimum per language")
    parser.add_argument("--min-first", type=int, default=0, help="minimum first-choice fixes per language")
    parser.add_argument("--max-alerts", type=int, help="maximum total diagnostics on corrected sentences")
    parser.add_argument("--compare-image", help="local baseline, measured before the candidate")
    parser.add_argument("--no-regressions", action="store_true", help="reject per-sentence losses")
    args = parser.parse_args()
    if args.no_regressions and not args.compare_image:
        parser.error("--no-regressions requires --compare-image")
    main(args)
