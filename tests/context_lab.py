"""Opt-in local experiment, not a service feature. See docs/word-pairs.md."""
import argparse
import bz2
from collections import Counter
import hashlib
import io
import json
from pathlib import Path
import subprocess
from urllib.request import Request, urlopen

from compare_lt import repair, request, signature
from prose import MIN_PAIRS, pairs, utf16, verify_distinct

# Tatoeba weekly export 2026-12-19. Review a new revision before repinning.
FILES = {
    "ru": ("rus", 15758032, "5a1c3d7d01e26decf2f81fdd8b0a9de82e52b304d4cfea7767f575e8366d7a33", 1246798),
    "en": ("eng", 24989973, "3de4dfae557e97f78f579501f465af0623981aa51bcc56254277196c7258c347", 2043615),
}
CONTROLS = {
    "ru": [
        "Он надел на голову папку, спасаясь от дождя.",
        "На землю упал сухой сук.",
        "Кот спал у печки.",
        "Врач измерил температуру и сверил обе шкалы.",
        "Она пошла на балет.",
        "Этот том мне подарил дед.",
        "Дуб рос у дороги.",
        "Мы выбрали синий цвет."
    ],
    "en": [
        "Which breed of dog is that?",
        "Please pick up the litter in the park.",
        "I fastened my seat belt.",
        "She enjoys watching comedy shows.",
        "I could hear the sea from my room.",
        "He dropped the ball on the grass.",
        "She fried the eggs in a pan.",
        "He ate a peach after breakfast."
    ]
}


# Fixed development cases. The two spellings in a pair form the candidate
# inventory. The training counts never see either of these sentences.
def cases(code):
    for name in ("frames", "meaning"):
        for n, lang, a, b, c, d in pairs(name):
            if lang == code and (name == "meaning" or n in (*range(10, 14), *range(26, 30))):
                yield a, b, c, d


def config(code):
    rows = list(cases(code))
    candidates = sorted({tuple(sorted((b, c))) for a, b, c, d in rows})
    return dict(code=FILES[code][0], expected=FILES[code][3], pairs=candidates,
                probes=[[a+b+d, a+c+d] for a, b, c, d in rows], controls=CONTROLS[code])


def verified(code, directory):
    lang, size, digest, _ = FILES[code]
    name = lang + "_sentences.tsv.bz2"
    if directory:
        source = (directory / name).open("rb")
    else:
        url = f"https://downloads.tatoeba.org/exports/per_language/{lang}/{name}"
        source = urlopen(Request(url, headers={"User-Agent": "LanguageRule-local-evaluation/1.0"}), timeout=90)
    with source:
        data = source.read(size + 1)
    if len(data) != size or hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("unverified weekly archive: " + lang)
    with bz2.BZ2File(io.BytesIO(data)) as stream:
        raw = stream.read(200_000_001)
    if len(raw) > 200_000_000:
        raise ValueError("unexpected decompressed size")
    return raw


def experiment(code, directory):
    return run(config(code), verified(code, directory))


def run(settings, raw):
    data = json.dumps(settings).encode() + b"\n" + raw
    cmd = ["docker", "run", "--rm", "--pull=never", "--read-only", "--network=none",
           "--memory=192m", "--memory-swap=192m", "--cpus=1", "--cap-drop=ALL",
           "--security-opt=no-new-privileges:true", "-i", "proof-pairs:pilot"]
    return json.loads(subprocess.check_output(cmd, input=data, timeout=300))


def baseline(port, ref, code):
    """Measure the real checker and simulate the uppercase shortcut on its output."""
    stats = Counter()
    for a, b, c, d in cases(code):
        text, target = a+b+d, a+c+d
        hits = signature(text, request(port, code, text, ref))
        rank = repair(text, target, len(utf16(a))//2, len(utf16(a+b))//2, hits)
        stats.update(probes=1, restored=int(rank > 0))
    for n, lang, a, b, c, d in pairs("casing"):
        if lang != code:
            continue
        assert a.strip() and b[0].isupper()
        text = a+b+d
        hits = signature(text, request(port, code, text, ref))
        start, end = len(utf16(a))//2, len(utf16(a+b))//2
        visible = [h for h in hits if not (h[0].startswith("MORFOLOGIK_RULE_")
                                           and (h[1], h[1]+h[2]) == (start, end))]
        def found(rows):
            return any(p < end and p+length > start for _, p, length, *_ in rows)
        stats.update(casing=1, detected=int(found(hits)), after_skip=int(found(visible)),
                     repairable=int(repair(text, a+c+d, start, end, hits) > 0))
    # All names in these single-sentence controls are deliberately invented.
    for corpus in ("scope", "frames"):
        for n, lang, a, b, c, d in pairs(corpus):
            if lang != code or n not in (*range(2, 6), *range(18, 22)):
                continue
            text = a+c+d
            hits = signature(text, request(port, code, text, ref))
            stats["controls"] += 1
            stats["alerts"] += len(hits)
            for rule, p, length, *_ in hits:
                token = utf16(text)[2*p:2*(p+length)].decode("utf-16-le")
                if rule.startswith("MORFOLOGIK_RULE_") and p and token[:1].isupper():
                    stats["cleared"] += 1
    return stats


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--download", action="store_true", help="fetch two pinned public archives in memory")
    mode.add_argument("--archives", type=Path, help="directory containing those exact compressed files")
    mode.add_argument("--ports", type=int, nargs=2, metavar=("LT", "LR"), help="loopback, synthetic tests only")
    args = parser.parse_args()
    verify_distinct((name, pairs(name)) for name in (*MIN_PAIRS, "casing", "meaning"))
    if args.ports and (len(set(args.ports)) != 2 or not all(1 <= p <= 65535 for p in args.ports)):
        parser.error("use distinct loopback ports")
    for code in FILES:
        if args.ports:
            result = {name: baseline(port, name == "lt", code)
                      for name, port in zip(("lt", "lr"), args.ports)}
        else:
            result = experiment(code, args.archives)
        print(code, json.dumps(result, sort_keys=True), flush=True)
