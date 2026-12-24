"""Local one-click restoration on independently sourced corrections.

See PROVENANCE.md for credits, restrictions and non-GEC limitations.
The optional unprivileged offline Docker reader handles only a hash-pinned
Parquet input. No learner texts or Wikipedia rows are printed or saved.
"""
from collections import defaultdict
import csv
import hashlib
import io
import json
import re
import subprocess
from urllib.request import Request, urlopen

from external import corrupt, endpoints, key, local_checks, measure


DATA = {
    "ru-sentences": ("https://raw.githubusercontent.com/Russian-Learner-Corpus/rlc-annotated/"
                     "c84fb2de7db3668c59cd8cda7f79642bc59d9ac3/sentences.csv",
                     10623725, "2afd8fd075f8670ee7938e99e2efe033a4e038525c2bb50c1e471e410926be3d"),
    "ru": ("https://raw.githubusercontent.com/Russian-Learner-Corpus/rlc-annotated/"
           "c84fb2de7db3668c59cd8cda7f79642bc59d9ac3/rlc_test.csv",
           186675, "e4b62126633bb99be364e74321657c94c2c04c5996e5f5d4895df0a1a1746f25"),
    "en": ("https://huggingface.co/datasets/lang-uk/WikiEdits-MultiGEC/resolve/"
           "e97c87e8caa49c12999cdf498252406a2115eae2/wikiedits_multi_gec.parquet",
           18462282, "eddfa760c48d4c248709a6e7e842eb87d1fee426956c50baf4c56912be10029b"),
}

READER = """
import duckdb, sys, tempfile, json
with tempfile.NamedTemporaryFile(dir="/tmp") as f:
    f.write(sys.stdin.buffer.read())
    f.flush()
    conn = duckdb.connect(config={"threads": 1, "memory_limit": "230MB",
                                   "autoinstall_known_extensions": False, "autoload_known_extensions": False})
    conn.execute("LOAD parquet")
    table = conn.read_parquet(f.name)
    for pair in table.filter("language = 'english'").project("text, correction").fetchall():
        print(json.dumps(pair))
"""


def download(lang):
    url, size, digest = DATA[lang]
    req = Request(url, headers={"User-Agent": "LanguageRule-evaluation/1.0 (https://github.com/JohnJ255/LanguageRule)"})
    with urlopen(req, timeout=90) as response:
        data = response.read(size + 1)
    if len(data) != size or hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("unverified source: " + lang)
    return data


def rows(lang):
    data = download(lang)
    if lang == "ru":
        for row in csv.DictReader(io.StringIO(data.decode())):
            yield row["text_orig"], row["text_cor"]
        return
    cmd = ["docker", "run", "--rm", "--pull=never", "--network=none", "--read-only",
           "--tmpfs", "/tmp:rw,noexec,nosuid,size=40m", "--memory=512m", "--memory-swap=512m",
           "--cpus=.6", "--cap-drop=ALL", "--security-opt=no-new-privileges:true", "-i",
           "proof-gec-reader:1.4.4", "python", "-IB", "-c", READER]
    proc = subprocess.run(cmd, input=data, capture_output=True, timeout=120)
    if proc.returncode:
        raise RuntimeError("build the pinned evaluation-reader Docker target first")
    for line in proc.stdout.splitlines():
        yield json.loads(line)


def compact(source, target):
    """Isolate one small changed interval, including insertions and deletions."""
    left = 0
    while left < min(len(source), len(target)) and source[left] == target[left]:
        left += 1
    a, b = len(source), len(target)
    while min(a, b) > left and source[a-1] == target[b-1]:
        a -= 1
        b -= 1
    changes = source[left:a], target[left:b]
    if any(len(s) > 24 or len(s.split()) > 2 or any(c.isdigit() for c in s) for s in changes):
        return None
    if not "".join(changes).strip():
        return None
    return source[:left], *changes, source[a:]


def selected(pairs, limit=160, exclude=frozenset(), owners=None):
    refs = defaultdict(set)
    for src, dst in pairs:
        if not all(isinstance(t, str) and 15 <= len(t) <= 280 and t == t.strip()
                   and not re.search(r"[@<>\[\]{}|\r\n]|\d{5}|https?:|www\.", t, re.I)
                   for t in (src, dst)):
            continue
        refs[src].add(dst)
    seen = set()
    documents = set()
    for src in sorted(refs, key=key):
        if len(refs[src]) != 1 or src in seen:
            continue
        dst, = refs[src]
        change = compact(src, dst)
        if change is None or dst in seen:
            continue
        if src.casefold() in exclude or dst.casefold() in exclude:
            continue
        if owners is not None:
            if len(owners[src]) != 1:
                continue
            doc, = owners[src]
            if not doc or doc in documents:
                continue
            documents.add(doc)
        seen.update((src, dst))
        yield key(src), "human", *change
        if len(seen) == 2*limit:
            return


def continuation(lang, limit, *, reserved=None):
    previous = list(rows(lang))
    if lang == "en":
        # Greedy uniqueness can change if the old rows are filtered first.
        # Recreate the old prefix before taking the next 240 accepted pairs.
        records = list(selected(previous, 160 + limit))
        if reserved is not None:
            reserved.update((a+w+d).casefold() for _, _, a, b, c, d in records[:160] for w in (b, c))
        return records[160:]
    eligible, excluded, owners = document_pool(previous)
    return list(selected(eligible, limit, excluded, owners))


def document_pool(previous):
    """Exclude known RLC-Test documents before drawing any new examples."""
    excluded = {s.casefold() for pair in previous for s in pair}
    owners = defaultdict(set)
    blocked = set()
    pairs = []
    for row in csv.DictReader(io.StringIO(download("ru-sentences").decode())):
        doc = row["document_id"]
        if row["text"].casefold() in excluded or row["corrected"].casefold() in excluded:
            blocked.add(doc)
        if row["status"].strip():
            continue
        src = row["text"]
        owners[src].add(doc)
        pairs.append((src, row["corrected"]))
    return [(s, t) for s, t in pairs if owners[s].isdisjoint(blocked)], excluded, owners


def third(lang):
    return continuation(lang, 240)


def fourth(lang):
    """Never inject into a human-edit evaluation pair from this or the prior split."""
    return fourth_from(lang, continuation(lang, 1200))


def fourth_from(lang, pool):
    if len(pool) < 480:
        raise ValueError("incomplete fourth split")
    reserved = {a + word + d for _, _, a, b, c, d in pool[:480] for word in (b, c)}
    candidates = [(doc, a + c + d) for doc, _, a, _, c, d in pool[480:]]
    return {"human": pool[240:480], "injected": list(corrupt(lang, candidates, exclude=reserved))}


if __name__ == "__main__":
    parser = endpoints(__doc__)
    split = parser.add_mutually_exclusive_group()
    split.add_argument("--third", action="store_true",
                        help="one short edit per new RU document and the next 240 EN edits")
    split.add_argument("--fourth", action="store_true",
                       help="next 240 human edits plus 240 injections into distinct corrected texts")
    args = parser.parse_args()
    result = {}
    for lang in ("ru", "en"):
        pair = local_checks(lang, args)
        if args.fourth:
            result[lang] = {name: measure(sample, *pair) for name, sample in fourth(lang).items()}
            continue
        sample = third(lang) if args.third else list(selected(rows(lang)))
        if len(sample) != (240 if args.third else {"ru": 61, "en": 160}[lang]):
            raise ValueError("unexpected coverage")
        result[lang] = measure(sample, *pair)
    print(json.dumps(result, sort_keys=True, allow_nan=False))
