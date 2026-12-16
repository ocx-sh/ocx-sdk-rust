import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import version_records  # noqa: E402

SHA = "git+https://h/r@" + "a" * 40
COMMIT = "a" * 40
OTHER = "git+https://h/r@" + "b" * 40
OCI = "h/r/g:1@sha256:" + "c" * 64

FILES = {
    "Cargo.toml": f'[package]\nname = "x"\n[package.metadata.ocx-sdk]\nsdkgen = "{SHA}"\nminimum-ocx = "0.7.0"\ntested-ocx = "0.7.0"\n',
    "src/bootstrap/mod.rs": 'pub const TESTED_OCX: &str = "0.7.0";\n',
    "ocx.toml": '[group.test.tools]\nocx = "ocx.sh/ocx/cli:0.7.0-canary_1"\nocx-previous = "ocx.sh/ocx/cli:0.6.8_1"\n',
    "README.md": "It was tested against `ocx` 0.7.0.\n",
    "docs/reference/api.md": "- Minimum `ocx`: 0.7.0 (x)\n- Tested `ocx`: 0.7.0 (y)\n",
    "tests/conformance/PROVENANCE": f"generator: {SHA}\ncommit: {COMMIT}\nrepo: r\n",
    "tests/fixtures/contract/PROVENANCE": f"generator: {SHA}\ncommit: {COMMIT}\nrepo: r\n",
}


class Records(unittest.TestCase):
    def tree(self, changes: dict | None = None) -> Path:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for name, text in {**FILES, **(changes or {})}.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(text)
        return root

    def test_agreeing_records_are_green(self):
        self.assertEqual(version_records.findings(self.tree()), [])

    def test_the_real_tree_agrees(self):
        self.assertEqual(version_records.findings(), [])

    def test_each_version_record_that_drifts_is_red(self):
        for name, old, new in (
            ("Cargo.toml", 'tested-ocx = "0.7.0"', 'tested-ocx = "0.8.0"'),
            ("src/bootstrap/mod.rs", '"0.7.0"', '"0.8.0"'),
            ("ocx.toml", "cli:0.7.0-canary_1", "cli:0.8.0-canary_1"),
            ("README.md", "`ocx` 0.7.0", "`ocx` 0.8.0"),
            ("docs/reference/api.md", "Tested `ocx`: 0.7.0", "Tested `ocx`: 0.8.0"),
        ):
            with self.subTest(name):
                root = self.tree({name: FILES[name].replace(old, new)})
                self.assertTrue(any("tested ocx version differs" in f for f in version_records.findings(root)), name)

    def test_a_minimum_that_drifts_is_red(self):
        root = self.tree({"docs/reference/api.md": "- Minimum `ocx`: 0.6.0 (x)\n- Tested `ocx`: 0.7.0 (y)\n"})
        self.assertTrue(any("minimum ocx differs" in f for f in version_records.findings(root)))

    def test_a_provenance_generator_that_drifts_is_red(self):
        for name in version_records.PROVENANCE:
            with self.subTest(name):
                root = self.tree({name: f"generator: {OTHER}\n"})
                self.assertTrue(any("generator record differs" in f for f in version_records.findings(root)), name)

    def test_an_oci_record_agrees_and_a_changed_digest_is_red(self):
        cargo = FILES["Cargo.toml"].replace(SHA, OCI)
        prov = f"generator: {OCI}\n"
        names = version_records.PROVENANCE
        root = self.tree({"Cargo.toml": cargo, **{n: prov for n in names}})
        self.assertEqual(version_records.findings(root), [])
        root = self.tree({"Cargo.toml": cargo, names[0]: prov, names[1]: prov.replace("c", "d")})
        self.assertTrue(any("generator record differs" in f for f in version_records.findings(root)))

    def test_a_provenance_without_generator_is_red(self):
        root = self.tree({version_records.PROVENANCE[0]: "commit: x\n"})
        self.assertTrue(any("no generator record found" in f for f in version_records.findings(root)))

    def test_a_missing_record_is_red(self):
        root = self.tree({"README.md": "no version here\n"})
        self.assertTrue(any("README.md: no version found" in f for f in version_records.findings(root)))


if __name__ == "__main__":
    unittest.main()
