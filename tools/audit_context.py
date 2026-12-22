"""Opt-in offline evaluation of trusted LanguageTool 6.8 disambiguation data.

No XML is installed or written to the working tree. Only the two pinned files
are decoded, including their internal entities. The service does not accept DTDs.
"""
import argparse
from hashlib import sha256
import json
from shutil import copyfileobj
import subprocess
import tempfile
from urllib.request import urlopen
from xml.etree import ElementTree
from zipfile import ZipFile

from import_resources import BASE, DIGEST, PREFIX, URL

REFERENCE = {
    "ru": ("088da5e49938e7f4b1251e4de29de059822ab7e9fc299b07fbeca970b73d0f18", 77, 8),
    "en": ("79dc93188b002f0d017ba5831758b290f7925b618b58ece37371b3892ee81f61", 1017, 1864),
}


def check_floor(report):
    """Regression gates on the pinned annotation set, not a parity claim."""
    code = report["lang"]
    _, count, examples = REFERENCE[code]
    total, aligned, real, combined, seeded, unchanged = {
        "ru": (8, 8, 8, 8, 8, 0),
        "en": (463, 459, 437, 444, 438, 1292),
    }[code]
    positive = report["ambiguous"]
    negative = report["untouched"]
    if (not report["full_compiled"] or report["full_len"] != count
            or report["compiled"] != count or report["rejected"] or report["other"]
            or positive["total"] != total or negative["total"] != examples - total
            or negative["evaluated"] != negative["total"]):
        raise ValueError(f"{code}: incomplete context execution")
    for mode, floor in (("real", real), ("combined", combined), ("seeded", seeded)):
        if (positive[mode + "_evaluated"] != positive["aligned"]
                or positive["aligned"] < aligned or positive[mode + "_exact"] < floor):
            raise ValueError(f"{code}: regression in {mode} context checks")
    if negative["unchanged"] < unchanged:
        raise ValueError(f"{code}: more changes on untouched examples")


def audit(archive, image, details, check):
    digest = sha256()
    while block := archive.read(1024 * 1024):
        digest.update(block)
    if digest.hexdigest() != DIGEST:
        raise ValueError("unexpected archive checksum")
    with ZipFile(archive) as dist:
        for code, (expected, count, examples) in REFERENCE.items():
            raw = dist.read(PREFIX + BASE + f"resource/{code}/disambiguation.xml")
            if sha256(raw).hexdigest() != expected:
                raise ValueError("unexpected context XML checksum")
            xml = ElementTree.tostring(ElementTree.fromstring(raw), encoding="utf-8")
            cmd = ["docker", "run", "--rm", "--pull=never", "--read-only", "--network=none",
                   "--memory=384m", "--memory-swap=384m", "--cpus=1", "-i", image, code]
            result = json.loads(subprocess.check_output(cmd, input=xml, timeout=240))
            if (result["lang"], result["rows"], result["examples"]) != (code, count, examples):
                raise ValueError("incomplete context coverage report")
            if not details:
                del result["cases"]
            print(json.dumps(result, sort_keys=True), flush=True)
            if check:
                check_floor(result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--archive", help="local path to the pinned ZIP")
    source.add_argument("--download", action="store_true", help="fetch the verified reference")
    parser.add_argument("--image", default="proof-context", help="trusted local audit image")
    parser.add_argument("--details", action="store_true", help="include example indices and mismatch types")
    parser.add_argument("--check", action="store_true", help="fail on compilation or quality regressions")
    options = parser.parse_args()
    if options.archive:
        with open(options.archive, "rb") as archive:
            audit(archive, options.image, options.details, options.check)
    else:
        with tempfile.TemporaryFile() as archive:
            with urlopen(URL, timeout=120) as stream:
                copyfileobj(stream, archive)
            archive.seek(0)
            audit(archive, options.image, options.details, options.check)
