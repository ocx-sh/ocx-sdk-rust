import sys
import unittest
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import doc_examples_rs  # noqa: E402

FENCE = "```rust-run\n// doc: {slug}\nlet x = 1;\n```\n"
MODULE = "// doc: {slug}\n// doc-begin\nlet x = 1;\n// doc-end\n"


def run(pages: dict[str, str], modules: dict[str, str]) -> tuple[int, str]:
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "docs").mkdir()
        (root / "tests/docs").mkdir(parents=True)
        for name, text in pages.items():
            (root / "docs" / name).write_text(text)
        for name, text in modules.items():
            (root / "tests/docs" / name).write_text(text)
        out = StringIO()
        with redirect_stdout(out):
            code = doc_examples_rs.main(["--root", str(root / "docs"), "--tests", str(root / "tests/docs")])
        return code, out.getvalue()


class DocExamplesRs(unittest.TestCase):
    def test_a_matching_pair_is_clean(self):
        code, out = run({"a.md": FENCE.format(slug="a")}, {"a.rs": MODULE.format(slug="a")})
        self.assertEqual((code, out), (0, ""))

    def test_a_fence_without_a_key_fails(self):
        code, out = run({"a.md": "```rust-run\nlet x = 1;\n```\n"}, {})
        self.assertEqual(code, 1)
        self.assertIn("DOC-EX-01", out)

    def test_a_key_without_a_test_file_fails(self):
        code, out = run({"a.md": FENCE.format(slug="a")}, {})
        self.assertEqual(code, 1)
        self.assertIn("DOC-EX-02", out)
        self.assertIn("'a'", out)

    def test_a_module_without_a_fence_fails(self):
        code, out = run({}, {"b.rs": MODULE.format(slug="b")})
        self.assertEqual(code, 1)
        self.assertIn("b.rs", out)

    def test_the_harness_mode_is_refused(self):
        with redirect_stderr(StringIO()):
            self.assertEqual(doc_examples_rs.main(["--harness", "tests/docs"]), 2)


if __name__ == "__main__":
    unittest.main()
