import json
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import clippy_ratchet  # noqa: E402


def warn(code: str, path: str) -> str:
    return json.dumps({
        "reason": "compiler-message",
        "message": {"code": {"code": code}, "level": "warning", "spans": [{"file_name": path, "is_primary": True}]},
    })


def lines(*warnings: tuple[str, str, int]) -> list[str]:
    return [warn(code, path) for code, path, n in warnings for _ in range(n)]


BASE = {"clippy::needless_return": 2, "generated:clippy::too_many_arguments": 5}


class Count(unittest.TestCase):
    def test_keys_split_generated_from_hand_written(self):
        out = clippy_ratchet.count(lines(
            ("clippy::needless_return", "src/session.rs", 2),
            ("clippy::too_many_arguments", "src/generated/commands.rs", 3),
        ))
        self.assertEqual(out, {"clippy::needless_return": 2, "generated:clippy::too_many_arguments": 3})

    def test_non_warning_lines_and_codeless_messages_are_ignored(self):
        noise = ['{"reason":"build-finished"}', "not json", json.dumps({"reason": "compiler-message", "message": {"code": None, "level": "warning", "spans": []}})]
        self.assertEqual(clippy_ratchet.count(noise), {})


class Fixture(unittest.TestCase):
    def test_recorded_clippy_output_is_counted(self):
        path = Path(__file__).parent / "fixtures" / "ci" / "clippy_messages.jsonl"
        self.assertEqual(
            clippy_ratchet.count(path.read_text().splitlines()),
            {"clippy::needless_return": 1, "generated:clippy::too_many_arguments": 1},
        )


class Compare(unittest.TestCase):
    def test_equal_counts_pass(self):
        self.assertEqual(clippy_ratchet.regressions(BASE, dict(BASE)), [])

    def test_a_fall_passes(self):
        self.assertEqual(clippy_ratchet.regressions(BASE, {"clippy::needless_return": 1}), [])

    def test_a_per_code_rise_is_red(self):
        bad = clippy_ratchet.regressions(BASE, {**BASE, "clippy::needless_return": 3})
        self.assertEqual(len(bad), 1)
        self.assertIn("clippy::needless_return", bad[0])

    def test_a_new_code_is_red(self):
        self.assertEqual(len(clippy_ratchet.regressions(BASE, {**BASE, "clippy::new_lint": 1})), 1)

    def test_a_generated_rise_masked_by_a_hand_fall_is_red(self):
        now = {"clippy::needless_return": 0, "generated:clippy::too_many_arguments": 6}
        bad = clippy_ratchet.regressions(BASE, now)
        self.assertEqual(len(bad), 1)
        self.assertIn("generated:clippy::too_many_arguments", bad[0])


class Main(unittest.TestCase):
    def run_main(self, baseline: dict, msgs: list[str]) -> int:
        with TemporaryDirectory() as d:
            b, m = Path(d, "b.json"), Path(d, "m.jsonl")
            b.write_text(json.dumps(baseline))
            m.write_text("\n".join(msgs))
            return clippy_ratchet.main(["--baseline", str(b), "--messages", str(m)])

    def test_exit_codes(self):
        ok = lines(("clippy::needless_return", "src/a.rs", 2))
        self.assertEqual(self.run_main(BASE, ok), 0)
        self.assertEqual(self.run_main(BASE, ok + lines(("clippy::needless_return", "src/a.rs", 1))), 1)

    def test_missing_baseline_is_red(self):
        self.assertEqual(clippy_ratchet.main(["--baseline", "/nonexistent/b.json", "--messages", "/dev/null"]), 2)


if __name__ == "__main__":
    unittest.main()
