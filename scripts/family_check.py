#!/usr/bin/env python3
"""Family checks: the source and dependency rules every ocx SDK shares.

Fails on `Command::new` or a `.message` read in shipped code outside `src/generated/`
(test-only sources are skipped, see `is_test_source`), a default-build
direct dependency other than serde and serde_json, and `self setup` or a PATH or profile
write in `src/bootstrap/`, and drift between `agentic/rules/sdk-family.md` and the publishable
`lore/rules/sdk-family.md`. Exits 1 with one `path:line: reason` per finding.
"""
import re
import subprocess
import sys
import tomllib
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


def _declares_path_source(root: Path, name: str) -> bool:
    """True when `grimoire.toml` lists `name` with a path source (a `path` key or a ./ ../ / string)."""
    manifest = root / "grimoire.toml"
    if not manifest.is_file():
        return False
    found = []

    def walk(node):
        for key, value in node.items():
            if key == name:
                found.append(value)
            if isinstance(value, dict):
                walk(value)

    walk(tomllib.loads(manifest.read_text()))
    return any(
        ("path" in v) if isinstance(v, dict) else isinstance(v, str) and v.startswith(("./", "../", "/"))
        for v in found
    )


def _installed_form(text: str) -> list:
    """The publishable rule as installed: no `grim.requires` line, no bare `metadata:` line."""
    return [ln for ln in text.splitlines() if "grim.requires" not in ln and ln != "metadata:"]


def check_rule_sync(root: Path) -> tuple:
    """Return (findings, skip reason). Both files must agree once the installed copy exists."""
    lore, installed = root / "lore/rules/sdk-family.md", root / "agentic/rules/sdk-family.md"
    if not lore.is_file():
        return [], "lore/rules/sdk-family.md is absent"
    if not installed.is_file():
        if _declares_path_source(root, "sdk-family"):
            return ["agentic/rules/sdk-family.md: missing, but grimoire.toml declares a path source for sdk-family"], None
        return [], "agentic/rules/sdk-family.md is absent and grimoire.toml declares no path source for sdk-family"
    want, have = _installed_form(lore.read_text()), installed.read_text().splitlines()
    for n in range(max(len(want), len(have))):
        a = want[n] if n < len(want) else "<end of file>"
        b = have[n] if n < len(have) else "<end of file>"
        if a != b:
            return [f"agentic/rules/sdk-family.md:{n + 1}: differs from lore/rules/sdk-family.md; expected {a!r}, found {b!r}"], None
    return [], None


def main() -> int:
    root = Path(__file__).resolve().parents[1]
    tree = subprocess.run(
        ["cargo", "tree", "-e", "normal", "--no-default-features", "--depth", "1"],
        cwd=root, capture_output=True, text=True, check=True,
    ).stdout
    sync, skip = check_rule_sync(root)
    if skip:
        print(f"family:check: rule sync skipped, {skip}")
    findings = scan_source(root) + scan_deps(tree) + sync
    if findings:
        print("\n".join(findings), file=sys.stderr)
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
