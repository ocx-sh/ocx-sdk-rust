import contextlib
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import additive_contract as ac  # noqa: E402
import install_tool  # noqa: E402

SAMPLE = """100

--- failure constructible_struct_adds_field: struct exhaustively constructible through public API adds field ---

Failed in:
  field CleanArgs.quiet in /tmp/x/crate/src/generated/commands.rs:125
  field Clean.note in /tmp/x/crate/src/generated/types.rs:1518
"""


def load(directory: Path, name: str) -> dict:
    return json.loads((directory / name).read_text())


def clean_args(directory: Path) -> list:
    return ac._args(load(directory, "cli.json"), "clean")


class BuildContracts(unittest.TestCase):
    def build(self, builder):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        dest = Path(tmp.name) / "contract"
        builder(ac.BASE, dest)
        return dest

    def test_additive_adds_one_optional_flag_and_one_optional_report_field(self):
        dest = self.build(ac.additive)
        base_ids = [a["id"] for a in clean_args(ac.BASE)]
        added = [a for a in clean_args(dest) if a["id"] not in base_ids]
        self.assertEqual([(a["id"], a["required"]) for a in added], [("quiet", False)])
        clean = load(dest, "reports.json")["$defs"]["Clean"]
        self.assertEqual(sorted(clean["properties"]), ["items", "note"])
        self.assertEqual(clean["required"], ["items"])
        self.assertEqual(load(dest, "errors.json"), load(ac.BASE, "errors.json"))

    def test_negative_adds_one_required_positional(self):
        dest = self.build(ac.negative)
        base_ids = [a["id"] for a in clean_args(ac.BASE)]
        added = [a for a in clean_args(dest) if a["id"] not in base_ids]
        self.assertEqual([(a["id"], a["required"], a["position"]) for a in added], [("target", True, 1)])
        self.assertEqual(load(dest, "reports.json"), load(ac.BASE, "reports.json"))

    def test_base_is_not_modified(self):
        before = (ac.BASE / "cli.json").read_bytes()
        self.build(ac.additive)
        self.build(ac.negative)
        self.assertEqual((ac.BASE / "cli.json").read_bytes(), before)

    def test_breaks_parses_lint_and_added_fields(self):
        self.assertEqual(ac.breaks(SAMPLE), ({"constructible_struct_adds_field"}, {"CleanArgs.quiet", "Clean.note"}))
        self.assertEqual(ac.breaks("no break"), (set(), set()))


class Main(unittest.TestCase):
    def test_the_tool_path_uses_the_name_the_installer_writes(self):
        self.assertEqual(ac.SEMVER.name, install_tool.binary_name("cargo-semver-checks"))
        self.assertEqual(ac.SEMVER.parent, ac.ROOT / "target" / "tools")

    def main_with(self, additive_result, negative_result):
        results = iter([additive_result, negative_result])
        with mock.patch.object(ac, "run_case", lambda *args, **kwargs: next(results)), mock.patch.object(
            ac, "SEMVER", Path(__file__)
        ), contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            return ac.main()

    def test_a_non_breaking_additive_case_and_a_red_negative_control_pass(self):
        self.assertEqual(self.main_with((0, ""), (1, "--- failure struct_missing: gone ---")), 0)

    def test_a_breaking_additive_case_fails(self):
        self.assertEqual(self.main_with((1, "break"), (1, "--- failure struct_missing: gone ---")), 1)

    def test_a_green_negative_control_fails(self):
        self.assertEqual(self.main_with((0, ""), (0, "")), 1)

    def test_a_negative_control_that_fails_without_a_semver_break_fails(self):
        self.assertEqual(self.main_with((0, ""), (101, "error: could not compile")), 1)

    def test_a_missing_semver_checks_binary_fails_with_the_install_task(self):
        err = io.StringIO()
        with mock.patch.object(ac, "SEMVER", Path("/nonexistent/cargo-semver-checks")), contextlib.redirect_stderr(err):
            self.assertEqual(ac.main(), 1)
        self.assertIn("task tools:install", err.getvalue())


class SemverProof(unittest.TestCase):
    """Runs the real tools. Without cargo-semver-checks: a failure in CI, a printed skip elsewhere."""

    @classmethod
    def setUpClass(cls):
        if ac.SEMVER.exists():
            return
        reason = f"{ac.SEMVER} is missing; run `task tools:install`"
        if os.environ.get("CI"):
            raise AssertionError(reason)
        print(f"skipped SemverProof: {reason}", file=sys.stderr)
        raise unittest.SkipTest(reason)

    def test_additive_case_is_non_breaking_and_the_api_test_compiles(self):
        code, output = ac.run_case(ac.additive, check_api=True)
        self.assertEqual(code, 0, output)

    def test_negative_control_is_red(self):
        code, output = ac.run_case(ac.negative)
        self.assertNotEqual(code, 0)
        self.assertTrue(ac.breaks(output)[0], f"the control failed without a semver break:\n{output}")


if __name__ == "__main__":
    unittest.main()
