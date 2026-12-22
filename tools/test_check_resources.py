"""Exercise the data boundary on existing source files; no archives or downloads."""
from hashlib import sha256
from pathlib import Path
from unittest import TestCase

from check_resources import GROUPS, verify


class ImportBoundary(TestCase):
    def test_only_exact_files_once_each(self):
        root = Path(__file__).resolve().parents[1] / "tests" / "packs" / "xx"
        names = ("lexicon.tsv", "rules/agreement.xml", "language.json")
        manifest = "".join(
            f"{name} {sha256((root / name).read_bytes()).hexdigest()}\n" for name in sorted(names)
        )
        digest = sha256(manifest.encode()).hexdigest()
        fixture = {"demo": (digest, names)}
        self.assertEqual(verify(root, fixture), 3)
        for wrong in [
            {"demo": (digest, names[1:])},
            {"demo": (digest, names + ("notice.txt",))},
            {"demo": ("0" * 64, names)},
            {**fixture, "duplicate": (digest, names[:1])},
        ]:
            with self.assertRaises(ValueError):
                verify(root, wrong)

    def test_every_group_has_a_provenance_entry(self):
        record = (Path(__file__).resolve().parents[1] / "PROVENANCE.md").read_text("utf-8")
        for group in GROUPS:
            self.assertIn(f"| `{group}` |", record)
