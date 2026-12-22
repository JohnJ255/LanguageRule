"""Opt-in, text-free report on external spelling pairs and FLORES-200.

See docs/external.md for credits, licences, fixed sampling and limitations.
No corpora on disk. Only the public downloads use HTTPS; the two or three
checkers must already be listening on distinct IPv4 loopback ports.
"""
import argparse
from collections import Counter
import csv
from hashlib import sha256
import io
import json
import re
import tarfile
from urllib.request import Request, urlopen

from compare_edits import score, summary
from compare_lt import request, signature
from prose import utf16

SOURCES = {
    "ru": ("https://data.mendeley.com/public-files/datasets/mpwdrr6y3v/files/"
           "1ca956a8-3bf7-46e6-8478-04f29856f4e8/file_downloaded",
           651072, "b32c9866a6b69906950859a85a6966e319584dc58b3def0ecbe09274091824f4"),
    "en": ("https://en.wikipedia.org/w/index.php?title=Wikipedia:Lists_of_common_misspellings/"
           "For_machines&oldid=1199637275&action=raw",
           99150, "3b6a9290e5aaad968da7ec769a5174adb45247688ef7ae097fd2dd80237a3050"),
    "flores": ("https://dl.fbaipublicfiles.com/nllb/flores200_dataset.tar.gz",
               25585843, "b8b0b76783024b85797e5cc75064eb83fc5288b41e9654dabc7be6ae944011f6"),
}
WORD = {code: re.compile(r"(?<![\w'-])[" + letters + r"]{5,16}(?![\w'-])")
        for code, letters in (("ru", "а-яё"), ("en", "a-z"))}


def download(name):
    url, size, digest = SOURCES[name]
    req = Request(url, headers={"User-Agent": "LanguageRule-evaluation/1.0 (https://github.com/JohnJ255/LanguageRule)"})
    with urlopen(req, timeout=90) as response:
        data = response.read(size + 1)
    if len(data) != size or sha256(data).hexdigest() != digest:
        raise ValueError("unverified source: " + name)
    return data


def key(value):
    return sha256(("lr-external-v1:" + value).encode()).digest()


def words(lang, data, limit=240):
    lines = data.decode().splitlines()
    if lang == "ru":
        rows = csv.reader(lines)
        if next(rows) != ["incorrect", "correct"]:
            raise ValueError("unexpected header")
    else:
        rows = (line.strip().split("->") for line in lines if "->" in line)
    eligible = []
    for bad, good in rows:
        if bad != good and all(WORD[lang].fullmatch(w) for w in (bad, good)):
            eligible.append((bad, good))
    prefix = "Слово: " if lang == "ru" else "Word: "
    seen = set()
    for bad, good in sorted(eligible, key=lambda row: key("|".join(row))):
        if bad in seen or good in seen:
            continue
        seen.update([bad, good])
        yield good, "word", prefix, bad, good, "."
        if len(seen) == 2*limit:
            return
    raise ValueError("too few distinct spelling pairs")


def passages(blob, lang, split="devtest"):
    expected = {"devtest": 1012, "dev": 997}[split]
    code = {"ru": "rus_Cyrl", "en": "eng_Latn"}[lang]
    with tarfile.open(fileobj=io.BytesIO(blob), mode="r:gz") as archive:
        def lines(name):
            return archive.extractfile("./flores200_dataset/" + name).read().decode().splitlines()
        meta = lines("metadata_" + split + ".tsv")
        texts = lines(split + "/" + code + "." + split)
    if len(meta) != expected + 1 or len(texts) != expected or not meta[0].startswith("URL\t"):
        raise ValueError("unexpected FLORES structure")
    return [(row.split("\t")[0].split("#")[0], text) for row, text in zip(meta[1:], texts)]


def corrupt(lang, rows, limit=240):
    seen = set()
    for doc, text in sorted(rows, key=lambda row: key(row[1])):
        matches = list(WORD[lang].finditer(text))
        if not doc or not matches or text in seen or not 50 <= len(text) <= 220:
            continue
        seed = int.from_bytes(key(text)[:8], "big")
        m = matches[seed % len(matches)]
        good = m.group()
        kind = ("drop", "swap", "repeat")[(len(seen)//2) % 3]
        if kind == "drop":
            i = 1 + seed % (len(good)-2)
            bad = good[:i] + good[i+1:]
        elif kind == "swap":
            slots = [j for j in range(1, len(good)-2) if good[j] != good[j+1]]
            if not slots:
                continue
            i = slots[seed % len(slots)]
            bad = good[:i] + good[i+1] + good[i] + good[i+2:]
        else:
            bad = good + " " + good
        before, after = text[:m.start()], text[m.end():]
        changed = before + bad + after
        if changed in seen:
            continue
        seen.update([changed, text])
        yield doc, kind, before, bad, good, after
        if len(seen) == 2*limit:
            return
    raise ValueError("too few distinct sentences")


TASKS = ("ru-spelling", "ru-injected", "en-spelling", "en-injected")


def inputs(tasks):
    """A source outage must not silently turn a full report into a partial one."""
    names = {task[:2] if task.endswith("-spelling") else "flores" for task in tasks}
    return {name: download(name) for name in SOURCES if name in names}


def sample(task, files, fresh):
    if task not in TASKS:
        raise ValueError("unknown task")
    lang, kind = task.split("-")
    # The entire first half is excluded (both sides) by the greedy
    # uniqueness check in words(). Do not skip only the original typos.
    if kind == "spelling":
        return list(words(lang, files[lang], 480))[240:] if fresh else words(lang, files[lang])
    if not fresh:
        return corrupt(lang, passages(files["flores"], lang))
    articles, texts = set(), set()
    for code in ("ru", "en"):
        for doc, text in passages(files["flores"], code):
            articles.add(doc)
            texts.add(text)
    fresh_rows = [(doc, t) for doc, t in passages(files["flores"], lang, "dev")
                  if doc not in articles and t not in texts]
    return corrupt(lang, fresh_rows)


def measure(rows, check, baseline=None):
    docs = {}
    removed = added = 0
    for n, (doc, kind, prefix, bad, good, suffix) in enumerate(rows):
        counts = docs.setdefault(doc, (Counter(), Counter(), Counter()))
        text, target = prefix + bad + suffix, prefix + good + suffix
        edit = [(len(prefix), len(prefix + bad), [good])]
        order = [0, 1] if n % 2 == 0 else [1, 0]
        if baseline is not None:
            order.insert(n % 3, 2)
        alerts = {}
        for index in order:
            c = counts[index]
            try:
                hits = signature(text, baseline(text) if index == 2 else check(text, index == 0))
                controls = signature(target, baseline(target) if index == 2 else check(target, index == 0))
                alerts[index] = bool(controls)
                source, goal = utf16(text), utf16(target)
                fixed = any(source[:2*p] + utf16(v) + source[2*(p+n):] == goal
                            for _, p, n, options, *_ in hits for v in options)
                error = score(text, edit, hits)
                c.update(error)
                c.update(score(target, [], controls))
                c.update({"any": fixed, kind + "_first": error["tp"], kind + "_n": 1})
            except Exception:
                raise ValueError(f"missing or malformed result for pair {n+1}") from None
        if baseline is not None:
            removed += alerts[2] and not alerts[1]
            added += alerts[1] and not alerts[2]
    result = summary([row[:2] for row in docs.values()])
    if baseline is not None:
        delta = summary([(old, current) for _, current, old in docs.values()])
        result.update(baseline=delta["lt"], paired_vs_baseline=delta["paired_95"],
                      cleared_controls=removed, newly_alerted_controls=added)
    return result


def endpoints(description):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--download", action="store_true", required=True)
    parser.add_argument("--reference-port", type=int, required=True)
    parser.add_argument("--candidate-port", type=int, required=True)
    parser.add_argument("--baseline-port", type=int, help="optional previous LanguageRule build")
    return parser


def local_checks(lang, args):
    ports = [args.reference_port, args.candidate_port]
    baseline = None
    if args.baseline_port is not None:
        ports.append(args.baseline_port)
        def baseline(text):
            return request(args.baseline_port, lang, text, False)
    if len(set(ports)) != len(ports) or not all(1 <= p <= 65535 for p in ports):
        raise ValueError("use distinct loopback ports")
    return (lambda text, ref: request(ports[0 if ref else 1], lang, text, ref)), baseline


if __name__ == "__main__":
    parser = endpoints(__doc__)
    parser.add_argument("--fresh", action="store_true",
                        help="next disjoint word pairs and FLORES dev articles, not devtest")
    parser.add_argument("--only", action="append", choices=TASKS,
                        help="explicitly restrict tasks (repeatable); by default require all four")
    args = parser.parse_args()
    checks = {lang: local_checks(lang, args) for lang in ("ru", "en")}
    tasks = dict.fromkeys(args.only or TASKS)
    files = inputs(tasks)
    result = {}
    for task in tasks:
        lang, kind = task.split("-")
        result.setdefault(lang, {})[kind] = measure(sample(task, files, args.fresh), *checks[lang])
    print(json.dumps(result, sort_keys=True, allow_nan=False))
