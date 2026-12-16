import os
import shutil
import subprocess
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parents[1]
EXCLUDES = ("./target", "./site/node_modules", "./site/a11y/node_modules", "./site/dist")


@unittest.skipUnless(shutil.which("bash"), "bash is required")
class StageGuard(unittest.TestCase):
    def check(self, path: str) -> int:
        env = {**os.environ, "OCX_WINTEST_DIR": "unused"}
        return subprocess.run(["bash", str(SCRIPTS / "wintest.sh"), "--check-stage", path], env=env, capture_output=True).returncode

    def test_a_dedicated_directory_is_accepted(self):
        for path in ("/mnt/c/Users/me/ocx-sdk-wintest", "/mnt/d/a/b/wintest/", "/mnt/c/a/b/c/mywintest"):
            self.assertEqual(self.check(path), 0, path)

    def test_a_shallow_or_unnamed_directory_is_refused(self):
        for path in (
            "/mnt/c", "/mnt/c/Users", "/mnt/c/Users/me", "/mnt/c/Users/me/work", "/mnt/c/wintest", "/mnt/c/a/wintest",
            "/mnt/c/a/b/wintest/sub", "/mnt/c/a/../wintest/c", "/home/me/a/b/wintest", "/tmp/a/b/wintest",
        ):
            self.assertEqual(self.check(path), 2, path)


@unittest.skipUnless(shutil.which("bash"), "bash is required")
class Commands(unittest.TestCase):
    def dry_run(self, *args: str) -> subprocess.CompletedProcess:
        env = {**os.environ, "OCX_WINTEST_DIR": r"C:\Users\me\ocx-sdk-wintest"}
        return subprocess.run(["bash", str(SCRIPTS / "wintest.sh"), "--dry-run", *args], env=env, capture_output=True, text=True)

    def test_the_default_selection_runs_every_test_binary_that_needs_no_registry_and_the_doctests(self):
        out = self.dry_run().stdout
        for binary in ("api", "bootstrap", "bootstrap_net", "bootstrap_parity", "bootstrap_windows"):
            self.assertIn(f"--test\\ {binary}\\ ", out + " ", binary)
        self.assertIn("--doc", out)
        self.assertNotIn("integration", out)

    def test_arguments_after_a_double_dash_replace_the_selection(self):
        result = self.dry_run("--", "--test", "bootstrap_windows", "sharing")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("bootstrap_windows", result.stdout)
        self.assertNotIn("bootstrap_net", result.stdout)

    def test_a_stray_argument_is_a_usage_error(self):
        env = {**os.environ, "OCX_WINTEST_DIR": r"C:\Users\me\ocx-sdk-wintest"}
        result = subprocess.run(["bash", str(SCRIPTS / "wintest.sh"), "stray"], env=env, capture_output=True)
        self.assertEqual(result.returncode, 2)

    def test_a_rerun_keeps_the_build_directory(self):
        self.assertIn("! -name target", (SCRIPTS / "wintest.sh").read_text())


class Excludes(unittest.TestCase):
    def test_both_tar_copies_leave_out_node_modules_dist_and_target(self):
        for name in ("wintest.sh", "msrv_unlocked.sh"):
            text = (SCRIPTS / name).read_text()
            for entry in EXCLUDES:
                self.assertIn(f"--exclude={entry}", text, f"{name} {entry}")


if __name__ == "__main__":
    unittest.main()
