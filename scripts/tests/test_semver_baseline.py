import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import semver_baseline  # noqa: E402


def git(root: Path, *args: str) -> None:
    subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", *args],
        cwd=root, check=True, capture_output=True,
    )


class NewestRelease(unittest.TestCase):
    def repo(self) -> Path:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        git(root, "init", "-q")
        git(root, "commit", "-q", "--allow-empty", "-m", "one")
        return root

    def test_no_release_tag_means_no_baseline(self):
        root = self.repo()
        git(root, "tag", "v0.1.0-rc.1")
        git(root, "tag", "nightly")
        self.assertIsNone(semver_baseline.newest_release(root))

    def test_the_highest_version_wins_not_the_latest_tag(self):
        root = self.repo()
        git(root, "tag", "v0.9.0")
        git(root, "commit", "-q", "--allow-empty", "-m", "two")
        git(root, "tag", "v0.10.0")
        git(root, "commit", "-q", "--allow-empty", "-m", "three")
        git(root, "tag", "v0.2.0")
        self.assertEqual(semver_baseline.newest_release(root), "v0.10.0")

    def test_a_tag_not_reachable_from_head_is_ignored(self):
        root = self.repo()
        git(root, "tag", "v0.1.0")
        git(root, "commit", "-q", "--allow-empty", "-m", "after the tag")
        git(root, "checkout", "-q", "-b", "side")
        git(root, "commit", "-q", "--allow-empty", "-m", "side")
        git(root, "tag", "v0.5.0")
        git(root, "checkout", "-q", "-")
        self.assertEqual(semver_baseline.newest_release(root), "v0.1.0")


class Baseline(unittest.TestCase):
    def repo(self) -> Path:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        git(root, "init", "-q", "-b", "main")
        git(root, "commit", "-q", "--allow-empty", "-m", "no crate yet")
        return root

    def crate_commit(self, root: Path, message: str = "crate") -> str:
        (root / "Cargo.toml").write_text(message)
        git(root, "add", "Cargo.toml")
        git(root, "commit", "-q", "-m", message)
        return subprocess.run(["git", "rev-parse", "HEAD"], cwd=root, capture_output=True, text=True).stdout.strip()

    def test_a_tag_at_head_is_excluded_and_the_previous_tag_is_used(self):
        root = self.repo()
        self.crate_commit(root, "one")
        git(root, "tag", "v0.1.0")
        self.crate_commit(root, "two")
        git(root, "tag", "v0.2.0")
        self.assertEqual(semver_baseline.baseline(root, "main"), "v0.1.0")

    def test_a_lone_tag_at_head_falls_back_to_the_first_crate_commit(self):
        root = self.repo()
        first = self.crate_commit(root, "one")
        self.crate_commit(root, "two")
        git(root, "tag", "v0.1.0")
        self.assertEqual(semver_baseline.baseline(root, "main"), first)

    def test_no_tag_uses_the_first_main_commit_that_has_cargo_toml(self):
        root = self.repo()
        first = self.crate_commit(root, "one")
        self.crate_commit(root, "two")
        self.assertEqual(semver_baseline.baseline(root, "main"), first)

    def test_neither_a_tag_nor_a_crate_before_head_means_skip(self):
        root = self.repo()
        self.assertIsNone(semver_baseline.baseline(root, "main"))
        self.crate_commit(root, "only")
        self.assertIsNone(semver_baseline.baseline(root, "main"), "the first crate commit is HEAD itself")
        self.assertIsNone(semver_baseline.baseline(root, "origin/main"), "a missing main ref is a skip, not an error")


if __name__ == "__main__":
    unittest.main()
