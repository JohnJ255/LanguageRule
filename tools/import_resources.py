"""Build-only, data-only import. Never execute any part of the input archive."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from shutil import copyfileobj
import sys
import tempfile
from urllib.request import urlopen
from zipfile import ZipFile

VERSION = "6.8"
DIGEST = "f04aecf37e35ef17d44b336da9668a5a3a871edd14bd83a766a7e110b9ebcd21"
URL = ("https://repo.maven.apache.org/maven2/org/languagetool/"
       f"languagetool-standalone/{VERSION}/languagetool-standalone-{VERSION}.zip")
PREFIX = f"LanguageTool-{VERSION}/"
BASE = "org/languagetool/"


def extract(dist, dest):
    def save(path, data):
        path = dest / path
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as f:
            f.write(data)

    for name in dist.namelist():
        if not name.startswith(PREFIX) or name.endswith("/"):
            continue
        path = name[len(PREFIX):]
        if ".." in path.split("/") or "//" in path:
            raise ValueError("unexpected archive path")
        if path in {"README.md", "COPYING.txt"}:
            save(path, dist.read(name))
        elif path.startswith("third-party-licenses/"):
            save("notices/" + path.split("/", 1)[1], dist.read(name))
        elif path.startswith(BASE + "resource/"):
            rel = path[len(BASE + "resource/"):]
            language, _, file = rel.partition("/")
            if language not in ("ru", "en"):
                continue
            if (file in {"tags_russian.txt", "README.txt", "added.txt", "added_custom.txt",
                         "removed.txt", "removed_custom.txt"}
                    or file.startswith("hunspell/") and file.endswith(".txt")
                    or file.startswith(("russian", "hunspell/ru_RU")) and file.endswith((".dict", ".info"))
                    or "readme" in file and file.endswith((".html", ".txt"))):
                save(rel, dist.read(name))

    for lang in ("ru", "en"):
        save(f"{lang}/grammar.xml", dist.read(PREFIX + BASE + f"rules/{lang}/grammar.xml"))
    for file in ("specific_case.txt", "multiwords.txt"):
        save("en/" + file, dist.read(PREFIX + BASE + "resource/en/" + file))
    save("ru/messages.properties", dist.read(PREFIX + BASE + "MessagesBundle_ru.properties"))
    with ZipFile(BytesIO(dist.read(PREFIX + "libs/languagetool-core.jar"))) as bundle:
        save("en/messages.properties", bundle.read(BASE + "MessagesBundle_en.properties"))
        save("en/spelling_global.txt", bundle.read(BASE + "resource/spelling_global.txt"))
    with ZipFile(BytesIO(dist.read(PREFIX + "libs/english-pos-dict.jar"))) as en:
        save("en/pom.xml", en.read("META-INF/maven/org.languagetool/english-pos-dict/pom.xml"))
        for file in ("english.dict", "english.info", "english_synth.dict", "english_synth.info",
                     "english_tags.txt", "hunspell/en_US.dict", "hunspell/en_US.info"):
            save("en/" + file, en.read(BASE + "resource/en/" + file))


def main(dest, source=None):
    with tempfile.TemporaryFile() as archive:
        with (open(source, "rb") if source else urlopen(URL, timeout=90)) as stream:
            copyfileobj(stream, archive)
        archive.seek(0)
        digest = sha256()
        while block := archive.read(1024 * 1024):
            digest.update(block)
        if digest.hexdigest() != DIGEST:
            raise ValueError("unexpected archive checksum")
        with ZipFile(archive) as dist:
            extract(dist, Path(dest))


if __name__ == "__main__":
    main(*sys.argv[1:])
