#!/usr/bin/env python3
"""Check that every `compile_fail,E####` doctest of the crate fails with exactly its pinned error code.

Stable rustdoc only checks that a `compile_fail` snippet does not compile, so a snippet with a second,
unrelated error keeps passing after the protection it pins is removed. This script compiles each snippet
the way rustdoc would (`--extern ocx_sdk=<rlib>`, the edition of Cargo.toml, the snippet wrapped in `fn main`
unless it has one) and fails unless every error carries the pinned code and at least one error is reported.

Usage: compile_fail_check.py [source.rs ...]   (default: every src/**/*.rs except src/generated/**)
Every doc-comment fence line that names `compile_fail` is counted. One without a pinned error code, or in a form
this script cannot judge, fails the run, so no snippet is skipped silently. The run also fails when it finds no
snippet at all and when the crate library to compile against is missing.
The crate is built first with `cargo build --locked --all-features`; the rlib comes from cargo's JSON output.
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
import tempfile
import tomllib
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GENERATED = "src/generated"
FENCE = re.compile(r"^```compile_fail,(E\d{4})\s*$")
OPENS = re.compile(r"^```.*compile_fail")


@dataclass(frozen=True)
class Snippet:
    source: str
    line: int
    code: str
    text: str


def default_sources(root: Path) -> list[str]:
    """Every `src/**/*.rs` below `root` except the generated layer, as root-relative paths."""
    return sorted(
        path.relative_to(root).as_posix()
        for path in (root / "src").rglob("*.rs")
        if GENERATED not in path.relative_to(root).as_posix()
    )


def extract(source: str, path: str = "<memory>") -> tuple[list[Snippet], list[str]]:
    """The `compile_fail,E####` fences of the doc comments (`///` and `//!`) in `source`, and a message for each
    fence line that names `compile_fail` but is not one of those (no code, extra attributes) and for each fence
    that is still open when its doc comment ends. rustdoc still runs such a fence, so dropping it would hide it."""
    found: list[Snippet] = []
    refused: list[str] = []
    current: tuple[int, str, list[str]] | None = None

    def unclosed(fence: tuple[int, str, list[str]]) -> str:
        return f"{path}:{fence[0]}: the ```compile_fail,{fence[1]} fence is never closed before its doc comment ends"

    for number, raw in enumerate(source.splitlines(), 1):
        match = re.match(r"^\s*//[/!] ?(.*)$", raw)
        if not match:
            if current is not None:
                refused.append(unclosed(current))
            current = None
            continue
        body = match.group(1)
        if current is None:
            fence = FENCE.match(body)
            if fence:
                current = (number, fence.group(1), [])
            elif OPENS.match(body):
                refused.append(
                    f"{path}:{number}: `{body.strip()}` has no error code or is not the form "
                    "```compile_fail,E####, so it cannot be judged"
                )
        elif body.strip() == "```":
            found.append(Snippet(path, current[0], current[1], "\n".join(current[2]) + "\n"))
            current = None
        else:
            # rustdoc hides a line that starts with `# ` but still compiles it.
            current[2].append(re.sub(r"^#( |$)", "", body))
    if current is not None:
        refused.append(unclosed(current))
    return found, refused


def wrap(text: str) -> str:
    """The program rustdoc compiles for a snippet."""
    if re.search(r"\bfn main\b", text):
        return text
    inner = [line for line in text.splitlines() if line.startswith("#![")]
    body = [line for line in text.splitlines() if not line.startswith("#![")]
    return "\n".join([*inner, "#![allow(unused)]", "fn main() {", *body, "}", ""])


def error_codes(stderr: str) -> list[str | None]:
    """The code of each error diagnostic in rustc's JSON output (None for an error without a code)."""
    codes: list[str | None] = []
    for line in stderr.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if diagnostic.get("level") != "error" or str(diagnostic.get("message", "")).startswith("aborting due to"):
            continue
        code = diagnostic.get("code")
        codes.append(code["code"] if code else None)
    return codes


def judge(pinned: str, codes: list[str | None]) -> str | None:
    """None when the snippet fails with exactly the pinned code; otherwise what is wrong."""
    if not codes:
        return "compiles (no error reported)"
    if any(code != pinned for code in codes):
        shown = ", ".join(sorted({code or "no code" for code in codes}))
        return f"reports {shown}, pinned {pinned}"
    return None


def check(snippet: Snippet, rustc_args: list[str], edition: str, work: Path) -> str | None:
    program = work / "snippet.rs"
    program.write_text(wrap(snippet.text))
    done = subprocess.run(
        ["rustc", "--edition", edition, "--crate-type", "bin", "--crate-name", "snippet", "--emit=metadata",
         "--error-format=json", "--out-dir", str(work), *rustc_args, str(program)],
        capture_output=True, text=True,
    )
    return judge(snippet.code, error_codes(done.stderr))


def rustc_arguments(stdout: str) -> list[str]:
    """The rustc arguments that make `ocx_sdk` resolvable, from cargo's JSON output. Raises when no `ocx_sdk`
    library was built or its file is not on disk."""
    externs: dict[str, str] = {}
    for line in stdout.splitlines():
        try:
            message = json.loads(line)
        except ValueError:
            continue
        if message.get("reason") != "compiler-artifact" or "lib" not in message["target"]["kind"]:
            continue
        rlib = next((f for f in message["filenames"] if f.endswith(".rlib")), None)
        if rlib:
            name = message["target"]["name"].replace("-", "_")
            externs[name] = rlib
    if "ocx_sdk" not in externs:
        raise RuntimeError("cargo built no ocx-sdk rlib")
    missing = [rlib for rlib in externs.values() if not Path(rlib).is_file()]
    if missing:
        raise RuntimeError(f"the library to compile against is missing: {missing[0]}")
    args = ["-L", f"dependency={Path(externs['ocx_sdk']).parent / 'deps'}"]
    for name, rlib in externs.items():
        args += ["--extern", f"{name}={rlib}"]
    return args


def build_crate(root: Path) -> list[str]:
    """Build the crate with every feature; the rustc arguments that make `ocx_sdk` resolvable."""
    done = subprocess.run(
        ["cargo", "build", "--locked", "--all-features", "--lib", "--message-format=json-render-diagnostics"],
        cwd=root, capture_output=True, text=True,
    )
    if done.returncode != 0:
        raise RuntimeError(f"cargo build failed:\n{done.stderr}")
    return rustc_arguments(done.stdout)


def collect(root: Path, sources: list[str]) -> tuple[list[Snippet], list[str]]:
    """Every snippet and every refused fence of `sources`; a refusal when none was found."""
    snippets: list[Snippet] = []
    refused: list[str] = []
    for path in sources:
        found, bad = extract((root / path).read_text(), path)
        snippets += found
        refused += bad
    if not snippets:
        refused.append("no compile_fail,E#### snippet found")
    return snippets, refused


def main(argv: list[str]) -> int:
    sources = argv or default_sources(ROOT)
    edition = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"].get("edition", "2021")
    snippets, refused = collect(ROOT, sources)
    for message in refused:
        print(f"compile_fail_check: {message}", file=sys.stderr)
    if not snippets:
        return 1
    try:
        rustc_args = build_crate(ROOT)
    except RuntimeError as error:
        print(f"compile_fail_check: {error}", file=sys.stderr)
        return 1
    failures = len(refused)
    with tempfile.TemporaryDirectory() as tmp:
        for snippet in snippets:
            problem = check(snippet, rustc_args, edition, Path(tmp))
            if problem:
                failures += 1
                print(f"{snippet.source}:{snippet.line}: {problem}", file=sys.stderr)
    print(f"compile_fail_check: {len(snippets)} snippets in {len(sources)} files, {failures} wrong")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
