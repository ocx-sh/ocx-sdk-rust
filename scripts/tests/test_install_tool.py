import copy
import hashlib
import io
import sys
import tarfile
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import install_tool  # noqa: E402


def archive_with(name: str, content: bytes) -> bytes:
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w:gz") as tar:
        info = tarfile.TarInfo(name)
        info.size = len(content)
        tar.addfile(info, io.BytesIO(content))
    return buffer.getvalue()


def pins_for(data: bytes, key: str = "linux-x86_64") -> dict:
    return {"cargo-shear": {"repo": "o/r", "tag": "v1", "assets": {key: ("x.tar.gz", hashlib.sha256(data).hexdigest())}}}


class InstallTool(unittest.TestCase):
    def test_the_binary_name_carries_exe_on_windows_only(self):
        self.assertEqual(install_tool.binary_name("cargo-shear", "windows-x86_64"), "cargo-shear.exe")
        self.assertEqual(install_tool.binary_name("cargo-shear", "linux-x86_64"), "cargo-shear")
        self.assertEqual(install_tool.binary_name("cargo-semver-checks", "darwin-aarch64"), "cargo-semver-checks")

    def test_installs_the_binary_when_the_digest_matches(self):
        data = archive_with("cargo-shear-x/cargo-shear", b"binary")
        with TemporaryDirectory() as dest:
            path = install_tool.install("cargo-shear", Path(dest), pins_for(data), lambda url: data, "linux-x86_64")
            self.assertEqual(path.read_bytes(), b"binary")

    def test_a_wrong_sha256_is_refused_and_nothing_is_written(self):
        data = archive_with("cargo-shear", b"binary")
        pins = copy.deepcopy(pins_for(data))
        pins["cargo-shear"]["assets"]["linux-x86_64"] = ("x.tar.gz", "0" * 64)
        with TemporaryDirectory() as dest:
            with self.assertRaisesRegex(install_tool.InstallError, "sha256 mismatch"):
                install_tool.install("cargo-shear", Path(dest), pins, lambda url: data, "linux-x86_64")
            self.assertEqual(list(Path(dest).iterdir()), [])

    def test_an_archive_without_exactly_one_binary_is_refused(self):
        data = archive_with("README", b"x")
        with TemporaryDirectory() as dest:
            with self.assertRaisesRegex(install_tool.InstallError, "expected 1"):
                install_tool.install("cargo-shear", Path(dest), pins_for(data), lambda url: data, "linux-x86_64")

    def test_a_host_without_a_pinned_archive_is_refused(self):
        data = archive_with("cargo-shear", b"x")
        with TemporaryDirectory() as dest:
            with self.assertRaisesRegex(install_tool.InstallError, "no pinned archive"):
                install_tool.install("cargo-shear", Path(dest), pins_for(data), lambda url: data, "plan9-mips")

    def test_a_non_https_url_is_refused(self):
        with self.assertRaisesRegex(install_tool.InstallError, "non-https"):
            install_tool.fetch("http://example.invalid/x")

    def fake(self, dest: Path, tool: str, output: str, code: int = 0) -> None:
        binary = dest / tool
        binary.write_text(f"#!/bin/sh\necho '{output}'\nexit {code}\n")
        binary.chmod(0o755)

    @unittest.skipIf(sys.platform == "win32", "shell stand-in binary")
    def test_the_pinned_version_counts_as_installed(self):
        pins = {"cargo-shear": {"tag": "v1.14.1"}}
        with TemporaryDirectory() as dest:
            self.fake(Path(dest), "cargo-shear", "Version: 1.14.1")
            self.assertTrue(install_tool.installed("cargo-shear", Path(dest), pins, "linux-x86_64"))

    @unittest.skipIf(sys.platform == "win32", "shell stand-in binary")
    def test_another_version_a_failing_binary_or_no_binary_is_not_installed(self):
        pins = {"cargo-shear": {"tag": "v1.14.1"}}
        with TemporaryDirectory() as dest:
            path = Path(dest)
            self.assertFalse(install_tool.installed("cargo-shear", path, pins, "linux-x86_64"))
            self.fake(path, "cargo-shear", "Version: 1.14.10")
            self.assertFalse(install_tool.installed("cargo-shear", path, pins, "linux-x86_64"))
            self.fake(path, "cargo-shear", "Version: 0.14.1")
            self.assertFalse(install_tool.installed("cargo-shear", path, pins, "linux-x86_64"))
            self.fake(path, "cargo-shear", "Version: 1.14.1", code=1)
            self.assertFalse(install_tool.installed("cargo-shear", path, pins, "linux-x86_64"))

    def test_every_pinned_digest_is_64_hex(self):
        for tool, pin in install_tool.TOOLS.items():
            for key, (name, digest) in pin["assets"].items():
                self.assertRegex(digest, r"^[0-9a-f]{64}$", f"{tool} {key} {name}")


if __name__ == "__main__":
    unittest.main()
