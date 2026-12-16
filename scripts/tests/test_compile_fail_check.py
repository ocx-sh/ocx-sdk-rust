import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import compile_fail_check as cfc  # noqa: E402

DOC = """\
/// Docs.
///
/// ```compile_fail,E0451
/// use ocx_sdk::Thing;
/// # let hidden = 1;
/// let _ = Thing { secret: 1 };
/// ```
/// ```
/// let _passes = 1;
/// ```
struct X;
"""


class Extract(unittest.TestCase):
    def test_only_compile_fail_fences_with_a_code_are_taken(self):
        found, refused = cfc.extract(DOC, "f.rs")
        self.assertEqual([(s.line, s.code) for s in found], [(3, "E0451")])
        self.assertIn("let hidden = 1;", found[0].text)
        self.assertEqual(refused, [])

    def test_a_compile_fail_fence_without_a_code_or_with_more_attributes_is_refused(self):
        source = "/// ```compile_fail\n/// let _ = 1;\n/// ```\n/// ```compile_fail,E0425,edition2021\n/// ```\n"
        found, refused = cfc.extract(source, "f.rs")
        self.assertEqual(found, [])
        self.assertEqual(len(refused), 2)
        self.assertIn("f.rs:1:", refused[0])
        self.assertIn("f.rs:4:", refused[1])

    def test_a_fence_still_open_when_its_doc_comment_ends_is_refused(self):
        ended_by_code = "/// ```compile_fail,E0451\n/// let _ = 1;\nstruct X;\n"
        found, refused = cfc.extract(ended_by_code, "f.rs")
        self.assertEqual(found, [])
        self.assertEqual(len(refused), 1)
        self.assertIn("f.rs:1:", refused[0])
        self.assertIn("never closed", refused[0])
        ended_by_the_file = "//! ```compile_fail,E0451\n//! let _ = 1;\n"
        found, refused = cfc.extract(ended_by_the_file, "g.rs")
        self.assertEqual((found, len(refused)), ([], 1))
        self.assertIn("g.rs:1:", refused[0])

    def test_prose_that_names_compile_fail_is_not_a_fence(self):
        found, refused = cfc.extract("//! A `compile_fail,E0451` snippet is a privacy case.\n", "f.rs")
        self.assertEqual((found, refused), ([], []))

    def test_a_bare_main_is_wrapped_and_an_existing_one_is_kept(self):
        self.assertIn("fn main() {", cfc.wrap("let _ = 1;\n"))
        self.assertEqual(cfc.wrap("fn main() {}\n"), "fn main() {}\n")


class Sources(unittest.TestCase):
    def test_every_source_but_the_generated_layer_is_scanned(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ("src/lib.rs", "src/a/b.rs", "src/generated/spawn.rs", "src/notes.txt"):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text("")
            self.assertEqual(cfc.default_sources(root), ["src/a/b.rs", "src/lib.rs"])

    def test_no_snippet_at_all_is_a_refusal(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "a.rs").write_text("/// ```\n/// let _ = 1;\n/// ```\nfn f() {}\n")
            snippets, refused = cfc.collect(root, ["a.rs"])
            self.assertEqual(snippets, [])
            self.assertEqual(refused, ["no compile_fail,E#### snippet found"])

    def test_an_unjudgeable_fence_is_reported_next_to_the_good_ones(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "a.rs").write_text("/// ```compile_fail,E0451\n/// x\n/// ```\n/// ```compile_fail\n/// ```\n")
            snippets, refused = cfc.collect(root, ["a.rs"])
            self.assertEqual(len(snippets), 1)
            self.assertEqual(len(refused), 1)


class Library(unittest.TestCase):
    def artifact(self, name: str, rlib: str) -> str:
        return json.dumps({"reason": "compiler-artifact", "target": {"name": name, "kind": ["lib"]}, "filenames": [rlib]})

    def test_a_missing_ocx_sdk_artifact_is_refused(self):
        with self.assertRaisesRegex(RuntimeError, "no ocx-sdk rlib"):
            cfc.rustc_arguments(self.artifact("serde", "/x/libserde.rlib"))

    def test_a_library_that_is_not_on_disk_is_refused(self):
        with self.assertRaisesRegex(RuntimeError, "is missing"):
            cfc.rustc_arguments(self.artifact("ocx-sdk", "/nonexistent/libocx_sdk.rlib"))

    def test_a_library_on_disk_gives_the_extern_arguments(self):
        with tempfile.TemporaryDirectory() as tmp:
            rlib = Path(tmp) / "libocx_sdk.rlib"
            rlib.write_text("")
            args = cfc.rustc_arguments(self.artifact("ocx-sdk", str(rlib)))
            self.assertIn(f"ocx_sdk={rlib}", args)


class Judge(unittest.TestCase):
    def test_exactly_the_pinned_code_passes(self):
        self.assertIsNone(cfc.judge("E0451", ["E0451", "E0451"]))

    def test_a_second_code_a_missing_code_and_no_error_fail(self):
        self.assertIn("E0063", cfc.judge("E0639", ["E0639", "E0063"]))
        self.assertIn("no code", cfc.judge("E0639", [None]))
        self.assertIn("compiles", cfc.judge("E0639", []))


class Compile(unittest.TestCase):
    """Drives real rustc against a tiny stand-in crate."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.tmp.cleanup)
        work = Path(cls.tmp.name)
        (work / "lib.rs").write_text("#![allow(dead_code)]\npub struct Thing { secret: u32 }\nimpl Thing { pub fn new() -> Self { Thing { secret: 0 } } }\n")
        subprocess.run(["rustc", "--edition", "2021", "--crate-type", "rlib", "--crate-name", "ocx_sdk", "--out-dir", str(work), str(work / "lib.rs")], check=True)
        cls.args = ["--extern", f"ocx_sdk={work / 'libocx_sdk.rlib'}"]
        cls.work = work

    def verdict(self, code: str, text: str):
        return cfc.check(cfc.Snippet("t.rs", 1, code, text), self.args, "2021", self.work)

    def test_one_pinned_error_passes(self):
        self.assertIsNone(self.verdict("E0451", "use ocx_sdk::Thing;\nlet _ = Thing { secret: 1 };\n"))

    def test_an_extra_unrelated_error_is_found(self):
        problem = self.verdict("E0451", "use ocx_sdk::Thing;\nlet _ = Thing { secret: 1 };\nlet _: u8 = \"x\";\n")
        self.assertIn("E0308", problem)

    def test_a_snippet_that_compiles_is_found(self):
        self.assertIn("compiles", self.verdict("E0451", "use ocx_sdk::Thing;\nlet _ = Thing::new();\n"))


if __name__ == "__main__":
    unittest.main()
