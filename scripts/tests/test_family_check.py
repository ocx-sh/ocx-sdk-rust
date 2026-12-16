import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import family_check  # noqa: E402

FIX = Path(__file__).parent / "fixtures" / "ci" / "family"


class Source(unittest.TestCase):
    def test_green_tree_has_no_findings(self):
        self.assertEqual(family_check.scan_source(FIX / "green"), [])

    def test_command_new_outside_generated_is_red(self):
        self.assertEqual(
            family_check.scan_source(FIX / "command_new"),
            ["src/session.rs:1: Command::new outside src/generated/"],
        )

    def test_message_read_outside_generated_is_red(self):
        self.assertEqual(
            family_check.scan_source(FIX / "message_read"),
            ["src/session.rs:1: .message read outside src/generated/"],
        )

    def test_self_setup_in_bootstrap_is_red(self):
        self.assertEqual(
            family_check.scan_source(FIX / "bootstrap_setup"),
            ["src/bootstrap/mod.rs:1: self setup or PATH/profile write in src/bootstrap/"],
        )

    def test_path_write_in_bootstrap_is_red(self):
        self.assertEqual(
            family_check.scan_source(FIX / "bootstrap_path"),
            ["src/bootstrap/mod.rs:1: self setup or PATH/profile write in src/bootstrap/"],
        )


class TestSources(unittest.TestCase):
    def scan(self, rel):
        with tempfile.TemporaryDirectory() as tmp:
            f = Path(tmp) / rel
            f.parent.mkdir(parents=True)
            f.write_text("let _ = Command::new(\"x\");\n")
            return family_check.scan_source(Path(tmp))

    def test_shipped_file_is_red(self):
        self.assertEqual(len(self.scan("src/x.rs")), 1)

    def test_tests_rs_passes(self):
        self.assertEqual(self.scan("src/x/tests.rs"), [])

    def test_tests_prefix_file_passes(self):
        self.assertEqual(self.scan("src/tests_local.rs"), [])

    def test_file_below_a_tests_dir_inside_src_is_red(self):
        self.assertEqual(len(self.scan("src/tests/helper.rs")), 1)
        self.assertEqual(len(self.scan("src/bootstrap/tests/helper.rs")), 1)

    def test_file_below_the_top_level_tests_dir_is_exempt(self):
        self.assertTrue(family_check.is_test_source("tests/support/mod.rs"))
        self.assertFalse(family_check.is_test_source("src/tests/support/mod.rs"))

    def test_name_must_be_tests_rs_or_tests_underscore(self):
        self.assertFalse(family_check.is_test_source("src/tests_local"))
        self.assertFalse(family_check.is_test_source("src/mytests.rs"))
        self.assertFalse(family_check.is_test_source("src/tests_local.txt"))


class Deps(unittest.TestCase):
    def test_serde_pair_is_green(self):
        self.assertEqual(family_check.scan_deps((FIX / "tree_green.txt").read_text()), [])

    def test_extra_default_dependency_is_red(self):
        self.assertEqual(
            family_check.scan_deps((FIX / "tree_red.txt").read_text()),
            ["Cargo.toml: default-build dependency ureq is not in the allowlist"],
        )


class RuleSync(unittest.TestCase):
    def tree(self, lore=None, installed=None, manifest=""):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for rel, text in (("lore/rules/sdk-family.md", lore), ("agentic/rules/sdk-family.md", installed), ("grimoire.toml", manifest)):
            if text is not None:
                (root / rel).parent.mkdir(parents=True, exist_ok=True)
                (root / rel).write_text(text)
        return root

    def test_filtered_copy_is_green(self):
        root = self.tree("a\nmetadata:\n  grim.requires: x\nb\n", "a\nb\n")
        self.assertEqual(family_check.check_rule_sync(root), ([], None))

    def test_drift_is_red_with_first_differing_line(self):
        root = self.tree("a\nb\n", "a\nc\n")
        findings, _ = family_check.check_rule_sync(root)
        self.assertEqual(len(findings), 1)
        self.assertIn("agentic/rules/sdk-family.md:2:", findings[0])

    def test_missing_copy_with_path_source_is_red(self):
        root = self.tree("a\n", None, '[rules]\nsdk-family = { path = "lore/rules/sdk-family.md" }\n')
        findings, _ = family_check.check_rule_sync(root)
        self.assertEqual(len(findings), 1)
        self.assertIn("agentic/rules/sdk-family.md: missing", findings[0])

    def test_missing_copy_without_path_source_is_skipped(self):
        root = self.tree("a\n", None, "[rules]\n")
        findings, skip = family_check.check_rule_sync(root)
        self.assertEqual(findings, [])
        self.assertTrue(skip)

    def test_absent_lore_is_skipped(self):
        self.assertTrue(family_check.check_rule_sync(self.tree())[1])


if __name__ == "__main__":
    unittest.main()
