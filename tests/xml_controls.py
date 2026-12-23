"""Separate negative XML examples shared with local LT 6.8 from differences.

Use only trusted, locally built replay images. The same ID anywhere in the
example counts, not necessarily the same message, range or replacement.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
import re
import subprocess
from xml.etree import ElementTree

from compare_lt import request

PIN = {
    "en": "25706320a5e186582ef62d53e6676f023602d71a14d38e73ed7632a8ccdf4d78",
    "ru": "e9bfa390cc417b07a72a762b14097451892355172d65dbe80e979251da2647ec",
}


def replay(image, *args):
    if not re.fullmatch(r"[a-z0-9][a-z0-9_./:-]*", image):
        raise ValueError("expected a local image name")
    base = ["docker", "run", "--rm", "--pull=never", "--read-only", "--network=none"]
    if args:
        cmd = ["--memory=128m", "--entrypoint=cat", image, *args]
    else:
        cmd = ["--cpus=1", "--memory=544m", "--memory-swap=768m", image, "--context", "--audit"]
    return subprocess.check_output(base + cmd, timeout=1800)


def cases(lines):
    result = {}
    for line in lines:
        if not line.startswith("case "):
            continue
        _, key, rule, outcomes = line.split()
        lang, number = key.split(":")
        index = (lang, int(number))
        if lang not in PIN or index in result or not set(outcomes) <= set("TCYRBMFNt"):
            raise ValueError("invalid replay row")
        result[index] = rule, outcomes
    if len(result) != 6215 or sum(len(v) for _, v in result.values()) != 22115:
        raise ValueError("incomplete or incompatible replay")
    return result


def grammar(code, data):
    if sha256(data).hexdigest() != PIN[code]:
        raise ValueError("grammar digest mismatch")
    root = ElementTree.fromstring(data)
    return [row.findall("example") for row in root.iter("rule")]


def compare(before, after, examples, check):
    if before.keys() != after.keys():
        raise ValueError("different row sets")
    result = {lang: Counter() for lang in PIN}
    for key, (rule, old) in before.items():
        name, new = after[key]
        code, number = key
        if name != rule or not 1 <= number <= len(examples[code]):
            raise ValueError("inconsistent replay row")
        stats = result[code]
        for a, b, example in zip(old, new, examples[code][number-1], strict=True):
            if (a in "FN") != (b in "FN"):
                raise ValueError("example changed polarity")
            if a != b:
                stats[a + "_to_" + b] += 1
            if "F" not in (a, b):
                continue
            if "correction" in example.attrib or example.get("type") in ("incorrect", "triggers_error"):
                raise ValueError("not a control")
            common = any(m["rule"]["id"] == rule for m in check(code, "".join(example.itertext())))
            for label, outcome in (("before", a), ("after", b)):
                if outcome == "F":
                    stats[label + ("_shared" if common else "_only")] += 1
    return result


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--baseline", required=True)
    p.add_argument("--candidate", required=True)
    p.add_argument("--reference-port", type=int, required=True)
    args = p.parse_args()
    if not 0 < args.reference_port <= 65535 or args.baseline == args.candidate:
        p.error("use a valid loopback port and two distinct replay images")
    examples = {lang: grammar(lang, replay(args.baseline, f"/data/{lang}/grammar.xml"))
                for lang in PIN}
    audits = [cases(replay(tag).decode().splitlines()) for tag in (args.baseline, args.candidate)]
    totals = compare(*audits, examples, lambda code, s: request(args.reference_port, code, s, True))
    print(json.dumps(totals, sort_keys=True))
