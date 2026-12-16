import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import corpus_check  # noqa: E402

RECORD = "h/r/g:1@sha256:" + "c" * 64


def done(code: int, out: str = "", err: str = "") -> subprocess.CompletedProcess:
    return subprocess.CompletedProcess([], code, out, err)


class PackageCorpus(unittest.TestCase):
    def corpus(self, result: subprocess.CompletedProcess) -> Path:
        with mock.patch.object(corpus_check.subprocess, "run", return_value=result) as run:
            path = corpus_check.package_corpus(RECORD)
        self.assertEqual(run.call_args.args[0][-1], RECORD)
        return path

    def test_reads_sdkgen_corpus_from_the_package_environment(self):
        items = [{"key": "PATH", "value": "/p"}, {"key": "SDKGEN_CORPUS", "value": "/p/share"}]
        self.assertEqual(self.corpus(done(0, json.dumps({"items": items}))), Path("/p/share"))

    def test_a_package_without_the_variable_is_an_error(self):
        with self.assertRaises(corpus_check.CheckError):
            self.corpus(done(0, json.dumps({"items": []})))

    def test_a_failing_ocx_is_an_error(self):
        with self.assertRaises(corpus_check.CheckError):
            self.corpus(done(1, err="boom"))


class Main(unittest.TestCase):
    def run_main(self, record: str, corpus: Path) -> int:
        with tempfile.TemporaryDirectory() as tmp:
            table = f"[package.metadata.ocx-sdk]\nsdkgen = '{record}'\n"
            (Path(tmp) / "Cargo.toml").write_text(table)
            with (
                mock.patch.object(corpus_check, "ROOT", Path(tmp)),
                mock.patch.object(corpus_check, "package_corpus", return_value=corpus),
                mock.patch.dict(corpus_check.os.environ, {"SDKGEN_CORPUS": str(corpus_check.VENDORED)}),
            ):
                return corpus_check.main()

    def test_an_oci_record_compares_with_the_package_and_not_with_an_inherited_variable(self):
        self.assertEqual(self.run_main(RECORD, corpus_check.VENDORED), 0)
        with tempfile.TemporaryDirectory() as empty:
            self.assertEqual(self.run_main(RECORD, Path(empty)), 1)

    def test_an_unrecognised_record_is_an_error(self):
        self.assertEqual(self.run_main("h/r/g@sha256:" + "c" * 64, corpus_check.VENDORED), 1)


class Compare(unittest.TestCase):
    def test_a_differing_file_is_an_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "a.json").write_text("x")
            files = {"a.json": Path(tmp) / "a.json"}
            corpus_check.compare(files, {"a.json": b"x"}, "ref")
            with self.assertRaises(corpus_check.CheckError):
                corpus_check.compare(files, {"a.json": b"y"}, "ref")


if __name__ == "__main__":
    unittest.main()
