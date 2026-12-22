"""Local one-click restoration on independently sourced corrections.

See docs/precision.md for credits, restrictions and non-GEC limitations.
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

from external import endpoints, key, local_checks, measure


DATA = {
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


def selected(pairs, limit=160):
    refs = defaultdict(set)
    for src, dst in pairs:
        if not all(isinstance(t, str) and 15 <= len(t) <= 280 and t == t.strip()
                   and not re.search(r"[@<>\[\]{}|\r\n]|\d{5}|https?:|www\.", t, re.I)
                   for t in (src, dst)):
            continue
        refs[src].add(dst)
    seen = set()
    for src in sorted(refs, key=key):
        if len(refs[src]) != 1 or src in seen:
            continue
        dst, = refs[src]
        change = compact(src, dst)
        if change is None or dst in seen:
            continue
        seen.update((src, dst))
        yield key(src), "human", *change
        if len(seen) == 2*limit:
            return


if __name__ == "__main__":
    args = endpoints(__doc__).parse_args()
    result = {}
    for lang in ("ru", "en"):
        pair = local_checks(lang, args)
        sample = list(selected(rows(lang)))
        if len(sample) != {"ru": 61, "en": 160}[lang]:
            raise ValueError("unexpected coverage")
        result[lang] = measure(sample, *pair)
    print(json.dumps(result, sort_keys=True, allow_nan=False))
