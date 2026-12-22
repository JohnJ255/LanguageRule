"""Check the pinned import before adding the project's own language packs.

Names and digests only. See PROVENANCE.md for terms per group. A matching
digest identifies data, never grants permission to redistribute it.
"""
from hashlib import file_digest, sha256
from pathlib import Path
import sys

GROUPS = {
    "distribution": (
        "dd24439a937dee4374919572af18f3d31edbec8c71f0596302311b9fc5a19ed3",
        (
            "COPYING.txt", "README.md", "notices/Apache-License.txt", "notices/BSD.txt",
            "notices/CC-Attr-SA-4.0.txt", "notices/CPL.txt", "notices/LGPL-2.1.txt",
            "notices/MIT-slf4j.txt", "notices/MIT.txt", "notices/Morfologik-license.txt",
            "notices/README.txt", "notices/icons.txt", "notices/segment-license.txt",
        ),
    ),
    "en_notices": (
        "14bcdc7f7e909b258ebe18e739de2370668b3550beca33e0f45c810b59ef403e",
        (
            "en/12dicts-readme.html", "en/agid-readme.txt", "en/pom.xml",
            "en/pos-readme.txt",
        ),
    ),
    "supplements": (
        "43cfa36bb6c5ba875d1f78d63d489e3c26a5df46e55f18ec063482f67d8274ca",
        (
            "en/added.txt", "en/added_custom.txt", "en/hunspell/ignore.txt",
            "en/hunspell/prohibit.txt", "en/hunspell/prohibit_custom.txt",
            "en/hunspell/spelling.txt", "en/hunspell/spelling_custom.txt",
            "en/hunspell/spelling_en-AU.txt", "en/hunspell/spelling_en-CA.txt",
            "en/hunspell/spelling_en-GB.txt", "en/hunspell/spelling_en-NZ.txt",
            "en/hunspell/spelling_en-US.txt", "en/hunspell/spelling_en-ZA.txt",
            "en/hunspell/spelling_merged.txt", "en/removed.txt", "en/removed_custom.txt",
            "ru/added.txt", "ru/added_custom.txt", "ru/hunspell/ignore.txt",
            "ru/hunspell/prohibit.txt", "ru/hunspell/spelling.txt", "ru/removed.txt",
            "ru/removed_custom.txt",
        ),
    ),
    "en_morphology": (
        "ba9a6e5379455e1df06549894367711e241004fc85e4ad3d52f5d56becd6fe56",
        (
            "en/english.dict", "en/english.info", "en/english_synth.dict",
            "en/english_synth.info", "en/english_tags.txt",
        ),
    ),
    "en_grammar": (
        "5c137d08d8b29fd27dbaf5be00635e0d2c791acfbede466b624073bfe1989d62",
        (
            "en/grammar.xml",
        ),
    ),
    "en_spelling": (
        "8ac581a67d61fe6b4d0b9030a91d9891ecca5dd54a304ceede257fc2bc0116a8",
        (
            "en/hunspell/en_US.dict", "en/hunspell/en_US.info",
        ),
    ),
    "messages": (
        "fe19db0645c66553470b8150441d1bc95187cb96327bbf881f7ad09def7971a2",
        (
            "en/messages.properties", "ru/messages.properties",
        ),
    ),
    "phrases": (
        "3ffa3a67efb0466c319f748956e2842cf043834816ed37784a177bd5be1ca5c8",
        (
            "en/multiwords.txt", "en/specific_case.txt", "en/spelling_global.txt",
        ),
    ),
    "aot": (
        "ad824f568667409f8dafe650ebbd5076f446a826d7e80cbfcb3e4698ea732ae3",
        (
            "ru/README.txt", "ru/hunspell/README.txt", "ru/hunspell/ru_RU.dict",
            "ru/hunspell/ru_RU.info", "ru/hunspell/ru_RU_yo.dict",
            "ru/hunspell/ru_RU_yo.info", "ru/russian.dict", "ru/russian.info",
            "ru/russian_synth.dict", "ru/russian_synth.info", "ru/tags_russian.txt",
        ),
    ),
    "ru_grammar": (
        "cc065ad62f37716b35d18d7b7db922c0b7fd2c97a4ebfc4e4ca1a7f9875a4ce3",
        (
            "ru/grammar.xml",
        ),
    ),
}


def verify(root, groups=GROUPS):
    """Reject extras, changed bytes, missing notices and ambiguous group membership."""
    expected = {name for _, paths in groups.values() for name in paths}
    if len(expected) != sum(len(paths) for _, paths in groups.values()):
        raise ValueError("duplicate resource assignment")
    present = set()
    for path in root.rglob("*"):
        if path.is_symlink() or not (path.is_file() or path.is_dir()):
            raise ValueError("unexpected object in import")
        if path.is_file():
            present.add(path.relative_to(root).as_posix())
    if present != expected:
        raise ValueError("incomplete or unreviewed resource set")
    for group, (digest, paths) in groups.items():
        manifest = sha256()
        for name in sorted(paths):
            with (root / name).open("rb") as stream:
                value = file_digest(stream, "sha256").hexdigest()
            manifest.update(f"{name} {value}\n".encode())
        if manifest.hexdigest() != digest:
            raise ValueError(f"resource group changed: {group}")
    return len(present)


if __name__ == "__main__":
    count = verify(Path(sys.argv[1]))
    print(f"Verified {count} imported files in {len(GROUPS)} groups (local use only)")
