"""Repeatable no-swap envelope probe. Synthetic requests only; cgroup v2."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import math
import subprocess
import time
from urllib.parse import urlencode
from urllib.request import build_opener, ProxyHandler

from service import docker

SAMPLES = {
    "ru": ("ru-RU", "книга", "книги", "На улице шёл дождь. В окне горел свет. ", "Вот ашибка."),
    "en": ("en-US", "children", "child", "It was a quiet day. ", "A speling mistake."),
}


def varied_paragraph(code, limit=9000):
    """Combine distinct control sentences, without cutting off the final word."""
    from prose import pairs
    rows = ("prose", "validation", "transfer", "holdout", "generalization",
            "preview", "acceptance", "field", "frontier", "bridge", "crossing")
    paragraph = ""
    for name in rows:
        for _, lang, before, _, good, after in pairs(name):
            if lang != code:
                continue
            sentence = before + good + after + " "
            if len(paragraph) + len(sentence) > limit:
                return paragraph
            paragraph += sentence
    return paragraph


def measure(codes, memory, morphology, seconds, image="proof-local:6.8", varied=False):
    args = ["--morphology-only"] if morphology else []
    languages = codes.split(",")
    samples = {code: varied_paragraph(code) for code in languages} if varied else {}
    start = time.monotonic()
    cid = docker("run", "--rm", "-d", "--read-only", "--pull=never", "--cpus=.6",
                 f"--memory={memory}m", f"--memory-swap={memory}m",
                 "-e", "PROOF_BIND=0.0.0.0", "-e", "EXPERIMENTAL_PARTIAL_CHECK=1",
                 "-e", "PROOF_LANGUAGES=" + codes, "-p", "127.0.0.1::8010", "-p", "127.0.0.1::8011",
                 image, *args)
    try:
        urls = ["http://" + docker("port", cid, str(port)) for port in (8010, 8011)]

        def query(n):
            code = languages[n % len(languages)]
            locale, word, expected, paragraph, mistake = SAMPLES[code]
            body = None
            action = (n // len(languages)) % 4
            if morphology or action == 0:
                url = urls[1] + "/forms?" + urlencode(dict(word=word, language=code))
            else:
                text = paragraph * (9000 // len(paragraph) if action == 1 else 1)
                if action == 1 and varied:
                    text = samples[code]
                text += mistake + " " + str(n)
                url = urls[0] + "/v2/check"
                body = urlencode(dict(text=text, language=locale, enabledOnly="false",
                                      disabledRules="MissingYO")).encode()
            before = time.monotonic()
            with build_opener(ProxyHandler({})).open(url, data=body, timeout=25) as response:
                result = json.load(response)
            if body is None:
                assert expected in result["forms"]
            else:
                assert any(m["rule"]["id"].startswith("MORFOLOGIK") for m in result["matches"])
            return (time.monotonic() - before) * 1000

        while True:
            try:
                query(0)
                break
            except OSError as exc:
                running = subprocess.run(
                    ["docker", "inspect", "--format", "{{.State.Running}}", cid],
                    capture_output=True, text=True, timeout=10)
                if running.returncode or running.stdout.strip() != "true":
                    raise RuntimeError(
                        f"{image} exited during startup (limit {memory} MiB); check Docker OOM events"
                    ) from exc
                if time.monotonic() - start > 30:
                    raise
                time.sleep(.1)
        cold = time.monotonic() - start
        if not morphology:
            with build_opener(ProxyHandler({})).open(urls[0] + "/v2/languages", timeout=10) as response:
                assert sorted(item["code"] for item in json.load(response)) == sorted(languages)
        times = []
        deadline = time.monotonic() + seconds
        with ThreadPoolExecutor(2) as pool:
            while len(times) < 8 or time.monotonic() < deadline:
                times.extend(pool.map(query, range(len(times), len(times)+2)))
        if not morphology:
            for action, name in ((0, "forms"), (1, "varied" if varied else "repeated"), (2, "short")):
                group = sorted(ms for n, ms in enumerate(times)
                               if min((n // len(languages)) % 4, 2) == action)
                if group:
                    print(name, f"n={len(group)}", f"p50={group[math.ceil(len(group)*.50)-1]:.2f}ms",
                          f"p95={group[math.ceil(len(group)*.95)-1]:.2f}ms")
        times.sort()
        metrics = docker("exec", cid, "cat", "/sys/fs/cgroup/memory.current",
                         "/sys/fs/cgroup/memory.peak", "/sys/fs/cgroup/memory.swap.peak",
                         "/sys/fs/cgroup/cpu.stat", "/sys/fs/cgroup/memory.events").splitlines()
        stats = dict(item.split() for item in metrics[3:])
        assert metrics[2] == "0" and stats["oom_kill"] == "0"
        print(codes, "morph" if morphology else "full", f"limit={memory}MiB",
              f"cold={cold:.2f}s", f"n={len(times)}", f"current={int(metrics[0])/2**20:.2f}MiB",
              f"peak={int(metrics[1])/2**20:.2f}MiB", f"cpu={int(stats['usage_usec'])/1e6:.2f}s",
              f"p50={times[math.ceil(len(times)*.50)-1]:.2f}ms",
              f"p95={times[math.ceil(len(times)*.95)-1]:.2f}ms", "swap=0",
              "limit_hits=" + stats["max"], flush=True)
    except BaseException:
        # A container killed during startup may already be gone (--rm).
        # Do not replace the original failure with a cleanup error.
        subprocess.run(["docker", "stop", "-t", "2", cid], capture_output=True, timeout=30)
        raise
    else:
        docker("stop", "-t", "2", cid)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--image", default="proof-local:6.8", help="trusted local build only")
    parser.add_argument("--seconds", type=int, default=15)
    parser.add_argument("--memory", type=int, default=256)
    parser.add_argument("--codes", choices=["ru", "en", "ru,en"], default="ru,en")
    parser.add_argument("--morphology-only", action="store_true")
    parser.add_argument("--varied", action="store_true", help="use distinct synthetic sentences for long requests")
    opts = parser.parse_args()
    if opts.varied and opts.morphology_only:
        parser.error("--varied requires full checking")
    measure(opts.codes, opts.memory, opts.morphology_only, opts.seconds, opts.image, opts.varied)
