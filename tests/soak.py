"""Paced RU/EN soak test of one disposable local container. No external data."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPConnection
import json
import math
import signal
import subprocess
import time
from urllib.parse import urlencode

from resources import varied_paragraph
from service import docker


def call(port, path, body=None, expected=200):
    conn = HTTPConnection("127.0.0.1", port, timeout=45)
    try:
        if isinstance(body, dict):
            body = urlencode(body)
        conn.request("GET" if body is None else "POST", path, body,
                     {"Content-Type": "application/x-www-form-urlencoded"})
        response = conn.getresponse()
        if response.status != expected or response.getheader("Cache-Control") != "no-store":
            raise RuntimeError(f"expected HTTP {expected}, got {response.status} or cacheable reply")
        return json.load(response)
    finally:
        conn.close()


def exercise(port, paragraphs, n, code):
    ru = code == "ru"
    locale, word, other, typo = (("ru-RU", "книга", "книги", "ашибка") if ru else
                                  ("en-US", "children", "child", "speling"))
    step = n % 8
    if step in (1, 5):
        action = "forms" if step == 1 else "analyze"
        result = call(port+1, f"/{action}?" + urlencode(dict(language=code, word=word)))
        if action == "forms":
            if result["status"] != "confirmed" or other not in result["forms"]:
                raise ValueError("invalid forms")
        elif not result["readings"]:
            raise ValueError("missing readings")
        return action
    if step in (3, 7):
        if step == 7:
            call(port+1, "/forms?language=en&word=a&word=b", expected=400)
            return "invalid"
        if ru:
            call(port, "/v2/check", b"language=ru-RU&text=%FF", 400)
            return "invalid"
        call(port, "/v2/check", dict(language=locale, text="🙂"*10001), 413)
        return "oversize"
    # Keep the typo inside its sentence. At a sentence boundary the
    # capitalization rule can legitimately win the overlap instead.
    prefix = "🙂 " + (paragraphs[code] if step == 0 else "") + ("Вот " if ru else "A ")
    # Check both isolation of personal vocabulary and the next ordinary
    # request. Suffix varies on every pass; there is no cached answer.
    params = dict(language=locale, text=f"{prefix}{typo}. {n}")
    if step == 2:
        params["personalWords"] = typo
    if step == 6:
        params.update(level="picky", wordChoice="strict")
    result = call(port, "/v2/check", params)
    offset = len(prefix.encode("utf-16-le")) // 2
    found = any(m["rule"]["id"].startswith("MORFOLOGIK") and
                (m["offset"], m["length"]) == (offset, len(typo)) for m in result["matches"])
    if found != (step != 2) or result["parity"] is not False:
        raise ValueError(f"unexpected {code} spelling, offset or profile at step {step}")
    return {0: "long", 2: "personal", 4: "short", 6: "strict"}[step]


def measure(cid):
    rows = docker("exec", cid, "cat", "/sys/fs/cgroup/memory.current",
                  "/sys/fs/cgroup/memory.peak", "/sys/fs/cgroup/memory.swap.peak",
                  "/sys/fs/cgroup/memory.events", "/sys/fs/cgroup/cpu.stat").splitlines()
    stats = dict(row.split() for row in rows[3:])
    if int(rows[2]) or int(stats["oom"]) or int(stats["oom_kill"]):
        raise RuntimeError("swap or out of memory")
    return dict(current_mib=round(int(rows[0])/2**20, 2), peak_mib=round(int(rows[1])/2**20, 2),
                cpu_s=round(int(stats["usage_usec"])/1e6, 2), limit_hits=int(stats["max"]),
                swap=0, oom=0)


def traffic(cid, port, seconds, window):
    paragraphs = {code: varied_paragraph(code) for code in ("ru", "en")}
    counts = Counter()
    times = []
    start = last = time.monotonic()
    checkpoint = start + window
    n = 0
    worst = 0

    def probe(code):
        before = time.monotonic()
        kind = exercise(port, paragraphs, n, code)
        return kind, (time.monotonic()-before)*1000

    with ThreadPoolExecutor(2) as pool:
        while True:
            for kind, elapsed in pool.map(probe, ("ru", "en")):
                times.append(elapsed)
                counts[kind] += 1
            n += 1
            now = time.monotonic()
            worst = max(worst, now-last)
            last = now
            if worst > 120:
                raise RuntimeError("interrupted workload")
            done = n >= 8 and now-start >= seconds
            if now >= checkpoint or done:
                times.sort()
                print(json.dumps(dict(elapsed_s=int(now-start), requests=sum(counts.values()),
                                      counts=counts, max_gap_s=round(worst, 2),
                                      window_n=len(times),
                                      p50_ms=round(times[math.ceil(.50*len(times))-1], 2),
                                      p95_ms=round(times[math.ceil(.95*len(times))-1], 2),
                                      **measure(cid))), flush=True)
                checkpoint = now + window
                times.clear()
            if done:
                break
            # This is a longevity probe, not a saturation benchmark.
            time.sleep(.45)


def run(image, port, seconds, window):
    cid = docker("run", "--rm", "--pull=never", "-d", "--read-only", "--cpus=.6",
                 "--memory=256m", "--memory-swap=256m",
                 "-e", "PROOF_BIND=0.0.0.0", "-e", "EXPERIMENTAL_PARTIAL_CHECK=1",
                 "-p", f"127.0.0.1:{port}:8010", "-p", f"127.0.0.1:{port+1}:8011", image)
    try:
        print("container", cid, "image", docker("inspect", "-f", "{{.Image}}", cid),
              "duration", seconds, flush=True)
        deadline = time.monotonic() + 90
        while True:
            probe = subprocess.run(["docker", "exec", cid, "languagerule", "--healthcheck"],
                                   capture_output=True, timeout=30)
            if probe.returncode == 0:
                break
            if time.monotonic() >= deadline or docker("inspect", "-f", "{{.State.Running}}", cid) != "true":
                raise RuntimeError("both HTTP listeners must be ready before starting the soak")
            time.sleep(1)
        traffic(cid, port, seconds, window)
        docker("exec", cid, "languagerule", "--healthcheck")
        if docker("inspect", "-f", "{{.RestartCount}}", cid) != "0":
            raise RuntimeError("container restarted")
    except BaseException:
        # --rm may already have removed a failed container. Do not mask
        # the original failure with a second error from cleanup.
        try:
            subprocess.run(["docker", "stop", "-t", "2", cid], capture_output=True, timeout=30)
        except (OSError, subprocess.TimeoutExpired):
            print("cleanup failed; check the test container ID", cid, flush=True)
        raise
    else:
        docker("stop", "-t", "2", cid)
    print("soak complete", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--image", required=True, help="trusted local full-service image or ID")
    parser.add_argument("--port", type=int, default=24870, help="first of two free loopback ports")
    parser.add_argument("--seconds", type=int, default=60)
    parser.add_argument("--window", type=int, default=600)
    args = parser.parse_args()
    if min(args.seconds, args.window) < 1 or not 1024 <= args.port < 65535:
        parser.error("invalid duration or port")
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    run(args.image, args.port, args.seconds, args.window)
