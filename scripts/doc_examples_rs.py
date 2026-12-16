#!/usr/bin/env python3
"""Run the docs-quality example binding (DOC-EX-01, DOC-EX-02) over `.rs` test files.

The installed `doc_examples.py` reads a binding key from the first ten lines of each file whose suffix is a row of
its RUNNERS table. This wrapper adds the `.rs` row, so `// doc: <slug>` in `tests/docs/<slug>.rs` counts. It is a
wrapper because `grim install` overwrites an edit to the installed script. Compiling and running the modules is
`cargo nextest run --test docs`, so `--harness` is refused here.
"""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

CHECKS = Path(__file__).resolve().parents[1] / ".claude/skills/docs-quality-reference/checks/doc_examples.py"


def main(argv: list[str]) -> int:
    if any(arg == "--harness" or arg.startswith("--harness=") for arg in argv):
        print("--harness is not supported for .rs files: run `cargo nextest run --test docs`", file=sys.stderr)
        return 2
    spec = importlib.util.spec_from_file_location("doc_examples", CHECKS)
    if spec is None or spec.loader is None:
        print(f"cannot load {CHECKS}", file=sys.stderr)
        return 2
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    # The row is never run as a command; it only admits `.rs` files to the key scan.
    module.RUNNERS[".rs"] = ["cargo", "nextest", "run", "--test", "docs"]
    return module.main(argv)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
