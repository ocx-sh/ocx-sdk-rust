#!/usr/bin/env python3
"""Family checks: the source and dependency rules every ocx SDK shares.

Fails on `Command::new` or a `.message` read in shipped code outside `src/generated/`
(test-only sources are skipped, see `is_test_source`), a default-build
direct dependency other than serde and serde_json, and `self setup` or a PATH or profile
write in `src/bootstrap/`. Exits 1 with one `path:line: reason` per finding.
"""
import re
import subprocess
import sys
from pathlib import Path

GENERATED = "src/generated/"
BOOTSTRAP = "src/bootstrap/"
ALLOWED_DEPS = {"serde", "serde_json"}
MACHINE_WRITE = re.compile(
    r"self setup|set_var\(\s*\"PATH\"|export\s+PATH|\bsetx\b"
    r"|\.(bashrc|zshrc|profile|bash_profile|zprofile)\b|config\.fish"
)
RULES = [
    (re.compile(r"\bCommand::new\b"), lambda rel: not rel.startswith(GENERATED), "Command::new outside src/generated/"),
    (re.compile(r"\.message\b"), lambda rel: not rel.startswith(GENERATED), ".message read outside src/generated/"),
    (MACHINE_WRITE, lambda rel: rel.startswith(BOOTSTRAP), "self setup or PATH/profile write in src/bootstrap/"),
]


def is_test_source(rel: str) -> bool:
    """Test-only Rust sources: files named tests.rs or tests_*.rs, and files below the top-level tests/ directory.

    Decided by path only. A shipped file with an inline `#[cfg(test)]` module is checked whole,
    and so is a file below any `tests` directory inside `src/`.
    """
    parts = rel.split("/")
    name = parts[-1]
    return parts[0] == "tests" or name == "tests.rs" or (name.startswith("tests_") and name.endswith(".rs"))


def scan_source(root: Path) -> list:
    findings = []
    for path in sorted((root / "src").rglob("*.rs")):
        rel = path.relative_to(root).as_posix()
        if is_test_source(rel):
            continue
        for n, line in enumerate(path.read_text().splitlines(), 1):
            findings += [f"{rel}:{n}: {why}" for rx, applies, why in RULES if applies(rel) and rx.search(line)]
    return findings


def scan_deps(tree: str) -> list:
    """`tree` is `cargo tree -e normal --no-default-features --depth 1` output."""
    names = {m.group(1) for line in tree.splitlines() if (m := re.match(r"^[├└]── (\S+) v", line))}
    return [f"Cargo.toml: default-build dependency {n} is not in the allowlist" for n in sorted(names - ALLOWED_DEPS)]


def main() -> int:
    root = Path(__file__).resolve().parents[1]
    tree = subprocess.run(
        ["cargo", "tree", "-e", "normal", "--no-default-features", "--depth", "1"],
        cwd=root, capture_output=True, text=True, check=True,
    ).stdout
    findings = scan_source(root) + scan_deps(tree)
    if findings:
        print("\n".join(findings), file=sys.stderr)
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
