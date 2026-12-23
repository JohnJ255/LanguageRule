"""Offline preflight of one Git commit and its full ancestry, not release approval."""
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tomllib
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[1]
LICENSE = "LGPL-2.1-or-later"
# Review before replacing a digest. No dictionary or dependency updates by accident.
REVIEWED = {
    "LICENSE": "20e50fe7aae3e56378ebf0417d9de904f55a0e61e4df315333e632a4d3555d95",
    "languages/ru/spelling.txt": "da29954ffa976ecfaedf76dffd20472e5f5fdf5c66aaa4a17e8921ee5c0b0a61",
    "tests/packs/xx/lexicon.tsv": "20e11dda0cc2963f520e4e0243b8259cec910bff5410262617a79923da30b2cb",
    "tests/lt68.properties": "4afaef5876ca01279f7877c3e216f4e1c2acac14c87bb36361d5d6e3aced62b7",
}
DEPENDENCIES = "aa6408dd0582652919447bf906458531157745d159d14738bea376243944062f"
REQUIRED = {*REVIEWED, "README.md", "PROVENANCE.md", "CONTRIBUTING.md", "Cargo.toml", "Cargo.lock",
            "docs/release.md", "tools/import_resources.py", "tools/check_resources.py",
            "languages/ru/language.json",
            "languages/en/language.json", "tests/packs/xx/language.json"}
PATHS = re.compile(
    r"\.gitignore|\.dockerignore|\.github/workflows/check\.yml|Dockerfile(?:\.format)?|"
    r"(?:docs/)?[\w-]+\.md|(?:src|examples|tests)/(?:\w+/)*\w+\.rs|"
    r"(?:tests|tools)/\w+\.py|tests/[\w-]+\.tsv|tests/packs/xx/rules/agreement\.xml|"
    r"languages/(?:(?:ru|en)/(?:rules/)?)?(?:README|Readme_EN)\.md|"
    r"languages/(?:ru|en)/(?:disambiguation|rules/(?!grammar\.)[\w-]+)\.xml",
    re.ASCII,
)
ALERTS = {
    "private path": r"(?i)/(?:home|users|mnt/[a-z])/|(?<!\w)[a-z]:[\\/]|\\\\wsl(?:\$|\.localhost)\\",
    "private key": r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----",
    "token": (r"\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[\w]{30,}|(?:AKIA|ASIA)[A-Z0-9]{16}"
              r"|sk-[\w-]{24,}|xox[baprs]-[\w-]{16,})"),
    "credential": (r"""(?i)\b(?:api[_-]?key|password|passwd|secret|access[_-]?token|auth[_-]?token)"""
                   r"""['"]?\s*[:=]\s*['"]?[A-Za-z0-9_./+=-]{8,}|"""
                   r"""\bbearer [\w.=-]{12,}|[a-z]+://[^\s/@:]+:[^\s/@]+@"""),
    "unexpected data": r"(?im)^version https://git-lfs\.github\.com/spec/|<!DOCTYPE\s+rules\b",
}


class Rejected(Exception):
    """Only print fixed diagnostics and object identifiers, not input or paths."""


def scan(text):
    if "\x00" in text or text.startswith("\ufeff"):
        raise Rejected("binary or BOM")
    for reason, pattern in ALERTS.items():
        if re.search(pattern, text):
            raise Rejected(reason)
    for domain in re.findall(r"(?i)\b[\w.+-]+@([\w.-]+\.\w+)\b", text):
        if domain.lower() not in {"example.org", "example.net", "example.com",
                                  "users.noreply.github.com"} and not domain.endswith((".test", ".invalid")):
            raise Rejected("mail address; use a synthetic example")


def check_path(path, mode, size, current):
    if mode not in {"100644", "100755"} or size > 256 * 1024:
        raise Rejected("non-file or oversized object")
    if not (path in REQUIRED or PATHS.fullmatch(path)
            or path == "Dockerfile.resources" and not current):
        raise Rejected("unreviewed file type or location")
    scan(path)


def check_blob(path, data):
    text = data.decode("utf-8")
    scan(text)
    if path.endswith("/language.json"):
        manifest = json.loads(text)
        if not isinstance(manifest, dict) or manifest.get("license") != LICENSE:
            raise Rejected("pack license")
    if path.endswith(".xml"):
        if "<!DOCTYPE" in text:
            raise Rejected("external XML")
        ids = [e.get("id", "") for e in ElementTree.fromstring(text).iter("rule")]
        prefix = "XX_" if path.startswith("tests/") else "LR_" + path.split("/")[1].upper() + "_"
        if not ids or any(not name.startswith(prefix) for name in ids):
            raise Rejected("unreviewed XML rule")
    if path in {"tests/summit-controls.tsv", "tests/snow-controls.tsv"}:
        # Unchanged prose has no [old|new] marker. This format is not
        # valid anywhere else, in particular not for dictionary rows.
        lines = text.splitlines()
        if len(lines) != 56 or len(set(lines)) != 56 or any(
            not re.fullmatch(r"(ru|en)\t(names|literal)\t[^\t\[\]|]{12,512}", line)
            for line in lines
        ):
            raise Rejected("invalid contrast controls")
        for lang in ("ru", "en"):
            for group, count in (("names", 12), ("literal", 16)):
                if sum(line.startswith(f"{lang}\t{group}\t") for line in lines) != count:
                    raise Rejected("incomplete contrast controls")
    elif path.endswith(".tsv") and path not in REVIEWED:
        for line in text.splitlines():
            if line and not line.startswith("#") and not re.fullmatch(
                r"(ru|en)\t[^\[\]]*\[[^|\[\]]+\|[^|\[\]]+\][^\[\]]*", line
            ):
                raise Rejected("not a bilingual test pair")


def check_inventory(files):
    if REQUIRED - files.keys() or any(not files[name].strip() for name in REQUIRED):
        raise Rejected("missing release documentation, pack or manifest")
    for name, digest in REVIEWED.items():
        if sha256(files[name]).hexdigest() != digest:
            raise Rejected("review changed " + name)
    package = tomllib.loads(files["Cargo.toml"].decode())["package"]
    if package.get("license") != LICENSE or package.get("publish") is not False:
        raise Rejected("crate license or publication policy")
    record = " ".join(files["PROVENANCE.md"].decode().split())
    lock = tomllib.loads(files["Cargo.lock"].decode())
    registered = []
    for item in lock["package"]:
        if "source" not in item:
            if item["name"] != package["name"] or item["version"] != package["version"]:
                raise Rejected("unreviewed local crate")
            continue
        registered.append((item["name"], item["version"], item["source"], item["checksum"]))
        if not re.search(r"(?<![\w-])" + re.escape(item["name"] + " " + item["version"])
                         + r"(?![\w-]|\.\d)", record):
            raise Rejected("unrecorded dependency version")
    if sha256(json.dumps(sorted(registered)).encode()).hexdigest() != DEPENDENCIES:
        raise Rejected("review external crates and refresh the dependency inventory")
    archive = re.search(rb'^DIGEST = "([a-f0-9]{64})"$', files["tools/import_resources.py"], re.M)
    if not archive or archive[1].decode() not in record:
        raise Rejected("unrecorded archive checksum")
    if any(name not in record for name in files if name.endswith(".tsv") and name not in REVIEWED):
        raise Rejected("unrecorded test corpus")


def git(*args):
    return subprocess.check_output(
        ["git", "--no-replace-objects", *args], cwd=ROOT, stderr=subprocess.DEVNULL,
        env={**os.environ, "GIT_NO_LAZY_FETCH": "1", "GIT_ALLOW_PROTOCOL": ""},
    )


def verify_snapshot(data, files, head):
    """The source-only candidate must contain exactly the checked bytes, not Git history."""
    remaining = set(files)
    folders = {parent.as_posix() for name in files for parent in Path(name).parents}
    with tarfile.open(fileobj=BytesIO(data), mode="r:") as archive:
        for item in archive:
            if item.uname not in ("root", "") or item.gname not in ("root", ""):
                raise Rejected("unexpected archive owner")
            for key, value in item.pax_headers.items():
                if (key, value) != ("comment", head):
                    raise Rejected("unexpected archive metadata")
            if item.isdir() and item.name in folders:
                continue
            if not item.isfile() or item.name not in remaining:
                raise Rejected("unexpected or duplicate archive entry")
            expected = files[item.name]
            if item.size != len(expected) or archive.extractfile(item).read() != expected:
                raise Rejected("archive content differs from reviewed source")
            remaining.remove(item.name)
    if remaining:
        raise Rejected("archive missing reviewed source")
    return sha256(data).hexdigest()


def audit():
    if git("rev-parse", "--is-shallow-repository").strip() != b"false":
        raise Rejected("full history required")
    head = git("rev-parse", "--verify", "HEAD^{commit}").decode().strip()
    commits = git("rev-list", head).decode().splitlines()
    if not commits or head not in commits:
        raise Rejected("incomplete commit list")
    seen, identities, files = set(), set(), {}
    for commit in commits:
        location = "commit " + commit[:12]
        try:
            header, _, message = git("cat-file", "commit", commit).decode().partition("\n\n")
            scan(message)
            for email in re.findall(r"(?m)^(?:author|committer) .*<([^>]+)>", header):
                if not email.endswith("@users.noreply.github.com"):
                    identities.add(email)
            # Walk every tree. rev-list --objects alone may hide a second
            # name or a different mode for a previously inspected blob.
            entries = git("ls-tree", "-rlz", commit).split(b"\0")
            for entry in entries:
                if not entry:
                    continue
                meta, name = entry.split(b"\t", 1)
                mode, kind, oid, size = meta.decode().split()
                location = "commit " + commit[:12] + " object " + oid[:12]
                if kind != "blob":
                    raise Rejected("unexpected object type")
                path = name.decode()
                check_path(path, mode, int(size), commit == head)
                if (path, oid) not in seen or commit == head:
                    data = git("cat-file", "blob", oid)
                    check_blob(path, data)
                    seen.add((path, oid))
                    if commit == head:
                        files[path] = data
        except Rejected as exc:
            raise Rejected(f"{location}: {exc}") from None
    print(f"HEAD {head}: {len(commits)} commits, {len(seen)} file versions, {len(files)} files")
    print(f"Manual review: {len(identities)} distinct non-noreply author/committer addresses")
    check_inventory(files)
    digest = verify_snapshot(git("archive", "--format=tar", head), files, head)
    print(f"Source-only tar SHA-256 (in memory): {digest}")


def main():
    try:
        audit()
    except Rejected as exc:
        print("BLOCKED:", exc, file=sys.stderr)
        return 1
    except (OSError, subprocess.CalledProcessError, ValueError, KeyError, TypeError,
            ElementTree.ParseError, RecursionError, tarfile.TarError):
        print("BLOCKED: unreadable Git history, encoding or metadata", file=sys.stderr)
        return 1
    print("Source checks passed. Not release approval; review authors, provenance and scope.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
