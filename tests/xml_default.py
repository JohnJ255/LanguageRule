"""All pinned XML controls, compared over loopback at the default HTTP level.

The replay binary intentionally enables picky rules; here we do not. An
alert on a control is a review candidate, not a human judgment of error.
"""
import argparse
from collections import Counter
import hashlib
import json
from xml.etree import ElementTree

from compare_lt import request
from xml_controls import PIN, replay


def controls(root):
    parents = {c: p for p in root.iter() for c in p}

    def inherited(node, name):
        while node is not None:
            if name in node.attrib:
                return node.get(name)
            node = parents.get(node)

    for index, row in enumerate(root.iter("rule"), 1):
        rule = inherited(row, "id")
        if not rule:
            raise ValueError("missing ID")
        if inherited(row, "default") in ("off", "temp_off") or rule == "MissingYO":
            continue
        for i, example in enumerate(row.findall("example")):
            if "correction" in example.attrib or example.get("type") in ("incorrect", "triggers_error"):
                continue
            yield (index, i), rule, "".join(example.itertext())


def load(image, lang):
    data = replay(image, f"/data/{lang}/grammar.xml")
    if hashlib.sha256(data).hexdigest() != PIN[lang]:
        raise ValueError("grammar digest mismatch")
    rows = list(controls(ElementTree.fromstring(data)))
    if len(rows) != {"en": 11051, "ru": 1357}[lang]:
        raise ValueError("incomplete controls")
    return rows


def measure(rows, call):
    results = {}
    for key, rule, text in rows:
        ids = [m["rule"]["id"] for m in call(text)]
        results[key] = (rule in ids, len(ids))
    return results


def compare(reference, baseline, candidate):
    if not reference or reference.keys() != baseline.keys() or baseline.keys() != candidate.keys():
        raise ValueError("unaligned HTTP samples")
    stats = Counter()
    for key, (shared, _) in reference.items():
        for name, data in (("lt", reference), ("before", baseline), ("after", candidate)):
            same, count = data[key]
            stats[name + "_messages"] += count
            stats[name + "_alerted"] += bool(count)
            stats[name + "_same_id"] += same
            if name != "lt":
                stats[name + "_only"] += same and not shared
                stats[name + "_shared"] += same and shared
        for label, index in (("same_id", 0), ("alerted", 1)):
            stats[label + "_new"] += bool(candidate[key][index]) and not baseline[key][index]
            stats[label + "_removed"] += bool(baseline[key][index]) and not candidate[key][index]
    return stats


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--replay", required=True)
    for name in ("reference", "baseline", "candidate"):
        parser.add_argument("--" + name + "-port", type=int, required=True)
    args = parser.parse_args()
    ports = args.reference_port, args.baseline_port, args.candidate_port
    if len(set(ports)) != 3 or not all(0 < p <= 65535 for p in ports):
        parser.error("use distinct loopback ports")
    for code in ("ru", "en"):
        samples = load(args.replay, code)
        measurements = [measure(samples, lambda s: request(port, code, s, port == ports[0]))
                        for port in ports]
        print(code, json.dumps(compare(*measurements), sort_keys=True), flush=True)
