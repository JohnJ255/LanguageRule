"""Exercise preflight failures without a second Git repo, network or real credentials."""
from contextlib import redirect_stderr
from io import StringIO
import unittest
from unittest.mock import patch

import release_check as release


class Preflight(unittest.TestCase):
    def test_control_text_is_not_a_general_tsv_exception(self):
        data = "".join(f"{lang}\t{kind}\tSynthetic sentence number {n}.\n"
                       for lang in ("en", "ru") for kind, count in (("literal", 16), ("names", 12))
                       for n in range(count)).encode()
        path = "tests/summit-controls.tsv"
        release.check_blob(path, data)
        for invalid in (data + data, data.replace(b"names", b"NNP"),
                        data.replace(b"en\tnames", b"en\tliteral", 1),
                        data.replace(b"number 0", b"number 1", 1),
                        data.replace(b"number", b"lemma\tTAG")):
            with self.assertRaises(release.Rejected):
                release.check_blob(path, invalid)
        with self.assertRaises(release.Rejected):
            release.check_blob("tests/arbitrary-controls.tsv", data)

    def test_snapshot_never_adds_history_or_silently_substitutes_files(self):
        files = {"src/lib.rs": b"demo"}

        def snapshot(entries, owner="root"):
            buf = release.BytesIO()
            with release.tarfile.open(fileobj=buf, mode="w") as tar:
                for name, content in entries:
                    item = release.tarfile.TarInfo(name)
                    item.uname = owner
                    item.size = len(content)
                    tar.addfile(item, release.BytesIO(content))
            return buf.getvalue()

        items = list(files.items())
        valid = snapshot(items)
        self.assertEqual(release.verify_snapshot(valid, files, "abc"), release.sha256(valid).hexdigest())
        for data in [snapshot([]), snapshot(items * 2), snapshot([("src/lib.rs", b"edit")]),
                     snapshot(items + [(".git/config", b"demo")]), snapshot(items, "personal")]:
            with self.assertRaises(release.Rejected):
                release.verify_snapshot(data, files, "abc")

    def test_hidden_assets_cannot_reuse_a_permitted_name_or_extension(self):
        release.check_path("languages/ru/disambiguation.xml", "100644", 123, current=True)
        for prefix in ("", "languages/", "languages/ru/", "languages/en/rules/"):
            release.check_path(prefix + "Readme_EN.md", "100644", 123, current=True)
        for path, mode, size in [
            ("languages/ru/Readme_EN.dict", "100644", 1),
            ("languages/other/Readme_EN.md", "100644", 1),
            ("dictionary.dict", "100644", 1), ("keys.env", "100644", 1),
            ("languages/en/rules/grammar.xml", "100644", 1),
            ("languages/en/disambiguation.bin", "100644", 1),
            ("src/module.rs", "120000", 9), ("src/module.rs", "160000", 9),
            ("tests/long.tsv", "100644", 300_000),
        ]:
            with self.subTest(path=path, mode=mode), self.assertRaises(release.Rejected):
                release.check_path(path, mode, size, current=True)
        for path, data in [
            ("src/lib.rs", b"a\0b"),
            ("tests/data.tsv", b"word\tlemma\tTAG\n"),
            ("languages/en/rules/new.xml", b'<rules><rule id="THIRD_PARTY"/></rules>'),
            ("languages/en/disambiguation.xml", b'<rules><rule id="LR_RU_WRONG"/></rules>'),
            ("languages/ru/language.json", b'{"locale":"ru-RU"}'),
            ("README.md", b"version https:" + b"//git-lfs.github.com/spec/v1"),
        ]:
            with self.subTest(path=path), self.assertRaises(release.Rejected):
                release.check_blob(path, data)
        release.check_blob("tests/pairs.tsv", "ru\t[снкг|снег] выпал.".encode())
        release.check_blob("languages/ru/rules/add.xml", b'<rules><rule id="LR_RU_DETAIL"/></rules>')

    def test_diagnostics_do_not_repeat_the_match(self):
        for sample in [
            "/" + "home/" + "sample/file", "X" + ":\\Users\\sample\\file",
            "sample@" + "internal.private", "ghp_" + "0" * 36,
            "-----BEGIN " + "PRIVATE KEY-----", "api_key" + "=value12345",
            "https:" + "//name:secret" + "@sample.invalid",
        ]:
            with self.subTest(kind="synthetic"), self.assertRaises(release.Rejected) as caught:
                release.scan(sample)
            self.assertNotIn(sample, str(caught.exception))
        release.scan("Address: dev@example.org")

    def test_removed_files_and_aliases_are_still_checked(self):
        def history(*args):
            queries = {
                ("rev-parse", "--is-shallow-repository"): b"false",
                ("rev-parse", "--verify", "HEAD^{commit}"): b"abc",
                ("rev-list", "abc"): b"abc\ndef",
                ("cat-file", "commit", "abc"): b"tree a\n\nremove fixture",
                ("cat-file", "commit", "def"): b"tree b\n\nadd fixture",
                ("ls-tree", "-rlz", "abc"): b"100644 blob 123 4\tREADME.md\0",
                ("ls-tree", "-rlz", "def"): b"100644 blob 123 4\tunwanted.asset\0",
                ("cat-file", "blob", "123"): b"demo",
            }
            return queries[args]

        errors = StringIO()
        with patch.object(release, "git", history), redirect_stderr(errors):
            self.assertEqual(release.main(), 1)
        self.assertIn("commit def object 123", errors.getvalue())
        self.assertNotIn("unwanted", errors.getvalue())
        with patch.object(release, "git", return_value=b"true"), self.assertRaises(release.Rejected):
            release.audit()

    def test_inventory_cannot_silently_lose_a_notice_or_change_locked_sources(self):
        files = dict.fromkeys(release.REQUIRED, b"fixture")
        source = "registry+https://example.org/test"
        entries = [("demo", "1.0.0", source, "abc")]
        digest = release.sha256(release.json.dumps(entries).encode()).hexdigest()
        archive = "0" * 64
        files["Cargo.toml"] = b'[package]\nname="app"\nversion="0"\nlicense="LGPL-2.1-or-later"\npublish=false'
        files["Cargo.lock"] = (
            '[[package]]\nname="app"\nversion="0"\n'
            f'[[package]]\nname="demo"\nversion="1.0.0"\nsource="{source}"\nchecksum="abc"'
        ).encode()
        files["tools/import_resources.py"] = f'DIGEST = "{archive}"'.encode()
        files["PROVENANCE.md"] = f"demo 1.0.0 {archive}".encode()
        reviewed = {p: release.sha256(files[p]).hexdigest() for p in release.REVIEWED}
        with patch.object(release, "REVIEWED", reviewed), patch.object(release, "DEPENDENCIES", digest):
            release.check_inventory(files)
            for path, data in [
                ("LICENSE", b"changed"), ("PROVENANCE.md", f"demo 1.0.01 {archive}".encode()),
                ("Cargo.toml", files["Cargo.toml"].replace(b"false", b"true")),
                ("Cargo.lock", files["Cargo.lock"].replace(b"abc", b"def")),
                ("tests/extra.tsv", b"demo"),
            ]:
                with self.subTest(path=path), self.assertRaises(release.Rejected):
                    release.check_inventory({**files, path: data})
