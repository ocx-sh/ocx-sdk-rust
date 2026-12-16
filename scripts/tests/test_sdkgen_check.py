import json
import shutil
import subprocess
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import sdkgen_check  # noqa: E402

FIXTURES = Path(__file__).resolve().parent / "fixtures" / "sdkgen"
SHA = "52c768ef073765f2412e347970d2b91c989d3a55"
GIT = f"git+https://github.com/ocx-sh/ocx@{SHA}"
DIGEST = "sha256:" + "a" * 64
PLATFORM = "sha256:" + "1" * 64
OCI = f"ghcr.io/ocx-sh/ocx/sdkgen:0.7.0-canary_20261215@{DIGEST}"
LOCK = (FIXTURES / "ocx.lock").read_text()


class SdkgenCheck(unittest.TestCase):
    def copy_tree(self, tmp: str) -> Path:
        dest = Path(tmp) / "generated"
        shutil.copytree(FIXTURES / "tree", dest)
        return dest

    def test_sdkgen_check_reds_on_one_byte_edit(self):
        with TemporaryDirectory() as tmp:
            committed = self.copy_tree(tmp)
            (committed / "sub" / "b.rs").write_text("pub fn c() {}\n")
            problems = sdkgen_check.diff_trees(FIXTURES / "tree", committed)
            self.assertEqual(problems, ["differs: sub/b.rs"])

    def test_sdkgen_check_reds_on_extra_file(self):
        with TemporaryDirectory() as tmp:
            committed = self.copy_tree(tmp)
            (committed / "hand.rs").write_text("")
            self.assertEqual(sdkgen_check.diff_trees(FIXTURES / "tree", committed), ["extra: hand.rs"])
            (committed / "hand.rs").unlink()
            (committed / "a.rs").unlink()
            self.assertEqual(sdkgen_check.diff_trees(FIXTURES / "tree", committed), ["missing: a.rs"])

    def test_clean_tree_has_no_problem(self):
        with TemporaryDirectory() as tmp:
            self.assertEqual(sdkgen_check.diff_trees(FIXTURES / "tree", self.copy_tree(tmp)), [])

    def test_sdkgen_check_refuses_an_index_unequal_to_lock(self):
        record = sdkgen_check.parse_record(OCI)
        sdkgen_check.check_lock(record, LOCK, {PLATFORM})
        for published in (set(), {DIGEST}, {PLATFORM, DIGEST}):
            with self.assertRaisesRegex(sdkgen_check.CheckError, "ocx.lock"):
                sdkgen_check.check_lock(record, LOCK, published)
        absent = sdkgen_check.parse_record(OCI.replace("sdkgen:0.7.0", "sdkgen:0.8.0"))
        with self.assertRaisesRegex(sdkgen_check.CheckError, "no entry"):
            sdkgen_check.check_lock(absent, LOCK, {PLATFORM})

    def test_index_digests_reads_every_platform_of_the_index(self):
        record = sdkgen_check.parse_record(OCI)
        out = json.dumps({"packages": [{"candidates": [{"digest": PLATFORM}, {"digest": DIGEST}]}]})
        with mock.patch.object(sdkgen_check.subprocess, "run", return_value=subprocess.CompletedProcess([], 0, out, "")) as run:
            self.assertEqual(sdkgen_check.index_digests(record), {PLATFORM, DIGEST})
        self.assertEqual(run.call_args.args[0][-1], OCI)
        with mock.patch.object(sdkgen_check.subprocess, "run", return_value=subprocess.CompletedProcess([], 1, "", "boom")):
            with self.assertRaisesRegex(sdkgen_check.CheckError, "boom"):
                sdkgen_check.index_digests(record)

    def test_sdkgen_check_parses_git_record(self):
        self.assertEqual(sdkgen_check.parse_record(GIT), sdkgen_check.GitRecord("https://github.com/ocx-sh/ocx", SHA))
        for bad in (GIT[:-1], GIT[:-30], "git+https://github.com/ocx-sh/ocx", "git+https://github.com/ocx-sh/ocx@main", GIT.upper(), ""):
            with self.assertRaises(sdkgen_check.CheckError, msg=bad):
                sdkgen_check.parse_record(bad)

    def test_parses_oci_record(self):
        self.assertEqual(
            sdkgen_check.parse_record(OCI),
            sdkgen_check.OciRecord("ghcr.io/ocx-sh/ocx/sdkgen:0.7.0-canary_20261215", DIGEST),
        )
        with self.assertRaises(sdkgen_check.CheckError):
            sdkgen_check.parse_record("ghcr.io/ocx-sh/ocx/sdkgen:0.7.0")

    def test_sdkgen_source_overrides_record(self):
        calls = []
        runner = lambda cmd, cwd=None: calls.append((cmd, cwd))
        with TemporaryDirectory() as tmp:
            sdkgen_check.generate(GIT, Path(tmp), {"SDKGEN_SOURCE": "/co"}, runner, LOCK)
            self.assertEqual(len(calls), 1)
            self.assertEqual(calls[0][1], Path("/co"))
            self.assertIn("ocx_sdkgen", calls[0][0])
            self.assertNotIn("install", calls[0][0])
            # An override skips the lock check: an OCI record unequal to the lock still generates.
            calls.clear()
            sdkgen_check.generate(OCI.replace("a" * 64, "2" * 64), Path(tmp), {"SDKGEN_SOURCE": "/co"}, runner, LOCK)
            self.assertEqual(len(calls), 1)

    def test_git_mode_installs_by_rev_and_oci_mode_execs_the_package(self):
        calls = []
        runner = lambda cmd, cwd=None: calls.append(cmd)
        with TemporaryDirectory() as tmp:
            sdkgen_check.generate(GIT, Path(tmp), {}, runner, LOCK)
            self.assertIn(SHA, calls[0])
            self.assertIn("--locked", calls[0])
            with mock.patch.object(sdkgen_check, "index_digests", return_value={PLATFORM}):
                sdkgen_check.generate(OCI, Path(tmp), {}, runner, LOCK)
            self.assertEqual(calls[-1][:4], ["ocx", "package", "exec", OCI])
            self.assertIn("ocx-sdkgen", calls[-1])


if __name__ == "__main__":
    unittest.main()
